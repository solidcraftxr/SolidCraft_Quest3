//! Stamps the digest of the source that computes models, which the host hands to the engine as it
//! starts (`set_evaluation_source`), as the desktop, the command line and the web app do: a design
//! file's saved model is trusted only by a program that names the same source, so without it every
//! design opened in the headset would be computed again.

#[path = "../solidcraft-cli/evaluation_source.rs"]
mod evaluation_source;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../solidcraft-cli/evaluation_source.rs");
    evaluation_source::stamp();
}
