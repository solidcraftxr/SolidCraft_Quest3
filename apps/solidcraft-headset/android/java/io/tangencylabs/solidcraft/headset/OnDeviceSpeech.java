package io.tangencylabs.solidcraft.headset;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;

import java.io.IOException;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * The headset's own ON-DEVICE speech recogniser for the headset app's speech thread
 * (apps/solidcraft-headset/src/speech/system.rs). The app's only Java: Android hands a recogniser's
 * events to a Java interface, which native code cannot be.
 *
 * What the microphone hears goes nowhere but the headset: the recogniser comes from
 * createOnDeviceSpeechRecognizer and nowhere else. SpeechRecognizer's ordinary factory must never be
 * called here: with a network it sends the sound to a server.
 *
 * The sound: the service opens the microphone itself (and plays a sound of its own as it does, and as
 * it lets go), or the native side holds the microphone and hands its sound over with feed(), which the
 * service reads from a pipe in the microphone's place (no sound is played then). A test file's sound
 * comes the same way.
 *
 * The native side calls from its own thread; each call is posted to the main looper, where
 * SpeechRecognizer wants to be. What happens comes back as lines the native side takes with poll():
 *   kind TAB code TAB level TAB ms since start TAB ms since stop (-1: not stopped) TAB text
 * The kinds the native side reads: available, started (this class's own, as a session starts), ready, begin,
 * level, partial, final, error, end.
 */
public final class OnDeviceSpeech implements RecognitionListener {
    /** Lines not taken yet, at most: past it the levels are dropped (nobody listens). */
    private static final int MOST_WAITING = 512;
    /** Pieces of sound handed over and not read by the service yet, at most: past it they are dropped. */
    private static final int MOST_FED = 512;

    private final Context context;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ConcurrentLinkedQueue<String> events = new ConcurrentLinkedQueue<>();
    private final AtomicInteger waiting = new AtomicInteger();
    // Main thread only:
    private SpeechRecognizer recogniser;
    private long startedAt, stoppedAt;
    private volatile ParcelFileDescriptor feedWrite; // sound is handed over to the session under way
    // Any thread: the sound handed over for the session that was started last.
    private volatile LinkedBlockingQueue<short[]> fed;
    private final AtomicInteger dropped = new AtomicInteger();

    public OnDeviceSpeech(Context context) {
        this.context = context;
    }

    /** One event "available" with code 1 or 0. */
    public void check() {
        main.post(() -> {
            boolean there = false;
            String why = "";
            try {
                there = SpeechRecognizer.isOnDeviceRecognitionAvailable(context);
            } catch (RuntimeException e) {
                why = e.toString();
            }
            put("available", there ? 1 : 0, 0f, why);
        });
    }

    /** Whether the app may use the microphone. */
    public boolean permitted() {
        try {
            return context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Has the headset ask its own question about the microphone. */
    public void ask() {
        main.post(() -> {
            try {
                if (context instanceof Activity) {
                    ((Activity) context).requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, 1);
                }
            } catch (RuntimeException e) {
                put("asked", -1, 0f, e.toString());
            }
        });
    }

    /**
     * Starts a session. `rate` 0: the service opens the microphone itself. Else the caller hands the sound over
     * with feed(), one channel of 16 bit samples at `rate` (Horizon OS 210 takes 16000 only), from this call on.
     * `style` 1: written as dictation, else as a search. `words`: to be favoured, ';' between them; the service
     * may ignore them.
     */
    public void start(String language, int rate, int style, String words) {
        // At once, on the caller's thread: what is handed over from now on is this session's.
        final LinkedBlockingQueue<short[]> sound = rate > 0 ? new LinkedBlockingQueue<>(MOST_FED) : null;
        fed = sound;
        main.post(() -> {
            startedAt = SystemClock.uptimeMillis();
            stoppedAt = 0;
            // The events carry no session's number: what was queued before this line is the session before's.
            put("started", 0, 0f, "");
            try {
                if (recogniser == null) {
                    recogniser = SpeechRecognizer.createOnDeviceSpeechRecognizer(context);
                    recogniser.setRecognitionListener(this);
                    put("created", 0, 0f, "");
                }
                Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
                intent.putExtra(
                        RecognizerIntent.EXTRA_LANGUAGE_MODEL,
                        style == 1 ? RecognizerIntent.LANGUAGE_MODEL_FREE_FORM : RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH);
                intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, language);
                intent.putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
                if (!words.isEmpty()) {
                    intent.putStringArrayListExtra(
                            RecognizerIntent.EXTRA_BIASING_STRINGS, new ArrayList<>(Arrays.asList(words.split(";"))));
                }
                if (sound != null) {
                    feedFrom(intent, sound, rate);
                }
                recogniser.startListening(intent);
            } catch (RuntimeException | IOException e) {
                put("error", -1, 0f, e.toString());
            }
        });
    }

    /**
     * Sound for the session started last (as start() says); nothing where that one takes none. Never waits:
     * past what the service is behind by, the sound is dropped, and how many pieces were is told by dropped().
     */
    public void feed(short[] samples) {
        LinkedBlockingQueue<short[]> sound = fed;
        if (sound != null && samples != null && samples.length > 0 && !sound.offer(samples)) {
            dropped.incrementAndGet();
        }
    }

    /** How many pieces of sound were dropped since this was last asked. */
    public int dropped() {
        return dropped.getAndSet(0);
    }

    /** No more sound; onResults or onError still follows. */
    public void stop() {
        main.post(() -> {
            stoppedAt = SystemClock.uptimeMillis();
            try {
                if (recogniser != null) {
                    recogniser.stopListening();
                }
            } catch (RuntimeException e) {
                put("error", -1, 0f, e.toString());
            }
        });
    }

    /** Ends the session without a result. */
    public void cancel() {
        main.post(() -> {
            endFeed();
            try {
                if (recogniser != null) {
                    recogniser.cancel();
                }
            } catch (RuntimeException e) {
                put("cancelled", -1, 0f, e.toString());
            }
        });
    }

    /** Lets the recogniser go; the next start makes a new one. */
    public void destroy() {
        main.post(() -> {
            endFeed();
            try {
                if (recogniser != null) {
                    recogniser.destroy();
                }
            } catch (RuntimeException e) {
                put("destroyed", -1, 0f, e.toString());
            }
            recogniser = null;
        });
    }

    /** The oldest event not taken yet, or null. */
    public String poll() {
        String line = events.poll();
        if (line != null) {
            waiting.decrementAndGet();
        }
        return line;
    }

    private void put(String kind, int code, float level, String text) {
        if (waiting.get() >= MOST_WAITING && kind.equals("level")) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        waiting.incrementAndGet();
        events.add(kind + "\t" + code + "\t" + level + "\t" + (now - startedAt) + "\t" + (stoppedAt > 0 ? now - stoppedAt : -1) + "\t"
                + text.replace('\n', ' ').replace('\r', ' '));
    }

    /** The service's own trust in the first text, 0..1; -1: it gives none. Only logged so far. */
    private static float confidence(Bundle results) {
        float[] scores = results == null ? null : results.getFloatArray(SpeechRecognizer.CONFIDENCE_SCORES);
        return scores == null || scores.length == 0 ? -1f : scores[0];
    }

    private static String first(Bundle results) {
        ArrayList<String> texts = results == null ? null : results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
        return texts == null || texts.isEmpty() || texts.get(0) == null ? "" : texts.get(0);
    }

    /**
     * The recogniser reads what is handed over (`sound`) from a pipe in place of the microphone. A service may
     * ignore this and listen to the room: the words tell.
     */
    private void feedFrom(Intent intent, LinkedBlockingQueue<short[]> sound, int rate) throws IOException {
        endFeed();
        ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
        // The plain one round it: the service reads the Intent by its classes' names, and knows that one.
        intent.putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, new ParcelFileDescriptor(new Handed(pipe[0], main)));
        intent.putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1);
        intent.putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, AudioFormat.ENCODING_PCM_16BIT);
        intent.putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, rate);
        ParcelFileDescriptor write = pipe[1];
        feedWrite = write;
        new Thread(() -> {
            put("feeding", 0, 0f, "");
            // A write waits while the pipe is full; it fails once the service has let its end go.
            try (OutputStream out = new ParcelFileDescriptor.AutoCloseOutputStream(write)) {
                while (feedWrite == write) {
                    short[] piece = sound.poll(20, TimeUnit.MILLISECONDS);
                    if (piece == null) {
                        continue;
                    }
                    byte[] bytes = new byte[piece.length * 2];
                    for (int i = 0; i < piece.length; ++i) {
                        bytes[2 * i] = (byte) piece[i];
                        bytes[2 * i + 1] = (byte) (piece[i] >> 8);
                    }
                    out.write(bytes);
                }
            } catch (IOException | InterruptedException e) {
                put("feed", 0, 0f, e.toString());
            }
        }, "speech sound").start();
    }

    /**
     * The writer sees it and closes its own end. The reading end is not closed here, however the session ends:
     * that is Handed's.
     */
    private void endFeed() {
        feedWrite = null;
    }

    /**
     * The pipe's reading end as the Intent carries it, closed once it has been handed to the service and
     * nowhere else.
     *
     * SpeechRecognizer does not write the Intent into its call to the service inside startListening(): it
     * queues that on the main looper, and until it is connected to the service it holds its queue back. A
     * reading end closed by then (a session cancelled, or followed by the next, right after it started) ended
     * the app: "Bad file descriptor", thrown on the main thread, where nothing can catch it. Being written
     * into the call copies the end, so this one can go after that; one that is never written (the recogniser
     * destroyed first) goes with the Intent, when that is collected.
     */
    private static final class Handed extends ParcelFileDescriptor {
        private final ParcelFileDescriptor end;
        private final Handler main;

        Handed(ParcelFileDescriptor end, Handler main) {
            super(end);
            this.end = end;
            this.main = main;
        }

        @Override
        public void writeToParcel(Parcel out, int flags) {
            try {
                super.writeToParcel(out, flags);
            } finally {
                // Once the call it was written into has gone, not inside it.
                main.post(() -> {
                    try {
                        end.close();
                    } catch (IOException ignored) {
                        // closed already
                    }
                });
            }
        }
    }

    @Override public void onReadyForSpeech(Bundle params) { put("ready", 0, 0f, ""); }
    @Override public void onBeginningOfSpeech() { put("begin", 0, 0f, ""); }
    @Override public void onRmsChanged(float db) { put("level", 0, db, ""); }
    @Override public void onBufferReceived(byte[] buffer) { }
    @Override public void onEndOfSpeech() { put("end", 0, 0f, ""); }
    @Override public void onError(int error) { endFeed(); put("error", error, 0f, ""); }
    @Override public void onResults(Bundle results) { endFeed(); put("final", 0, confidence(results), first(results)); }
    @Override public void onPartialResults(Bundle partial) { put("partial", 0, 0f, first(partial)); }
    @Override public void onEvent(int type, Bundle params) { put("event", type, 0f, ""); }
}
