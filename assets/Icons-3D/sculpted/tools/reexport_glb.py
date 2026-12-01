# Export the CURRENT editable family, preserving other manifest entries.
# Parent transforms are review placement; child transforms and mesh edits export.
import bpy,bmesh,json,struct
from pathlib import Path
COLORS={}
def linear_color(color):return color
def export_part(name, role, me, path):
    me.calc_loop_triangles()
    def game(v): return (v.x,v.z,-v.y)
    # glTF: a single named object and material, normals present; no UVs or textures.
    pos=[]; norms=[]; indices=[]; lookup={}
    for tri in me.loop_triangles:
        for vi in tri.vertices:
            normal=game(me.vertices[vi].normal if me.polygons[tri.polygon_index].use_smooth else me.polygons[tri.polygon_index].normal)
            key=(vi,)+tuple(round(v,7) for v in normal)
            if key not in lookup:
                lookup[key]=len(pos)//3; pos.extend(game(me.vertices[vi].co)); norms.extend(normal)
            indices.append(lookup[key])
    pbytes=struct.pack('<%sf'%len(pos),*pos); nbytes=struct.pack('<%sf'%len(norms),*norms); ibytes=struct.pack('<%sI'%len(indices),*indices)
    blob=pbytes+nbytes+ibytes
    coords=[game(v.co) for v in me.vertices]
    lo=[min(v[k] for v in coords) for k in range(3)]; hi=[max(v[k] for v in coords) for k in range(3)]
    gltf={'asset':{'version':'2.0','generator':'SolidCraft original icon pilot'},'scene':0,'scenes':[{'nodes':[0]}],
      'nodes':[{'name':name,'mesh':0}], 'meshes':[{'name':name,'primitives':[{'attributes':{'POSITION':0,'NORMAL':1},'indices':2,'material':0}]}],
      'materials':[{'name':role,'pbrMetallicRoughness':{'baseColorFactor':list(linear_color(COLORS[role])),'metallicFactor':0,'roughnessFactor':.7}}],
      'buffers':[{'byteLength':len(blob)}],
      'bufferViews':[{'buffer':0,'byteOffset':0,'byteLength':len(pbytes),'target':34962},{'buffer':0,'byteOffset':len(pbytes),'byteLength':len(nbytes),'target':34962},{'buffer':0,'byteOffset':len(pbytes)+len(nbytes),'byteLength':len(ibytes),'target':34963}],
      'accessors':[{'bufferView':0,'componentType':5126,'count':len(pos)//3,'type':'VEC3','min':lo,'max':hi},{'bufferView':1,'componentType':5126,'count':len(norms)//3,'type':'VEC3'},{'bufferView':2,'componentType':5125,'count':len(indices),'type':'SCALAR'}]}
    if role=='glass':gltf['materials'][0]['alphaMode']='BLEND'
    jb=json.dumps(gltf,separators=(',',':')).encode(); jb+=b' '*((-len(jb))%4)
    blob+=b'\0'*((-len(blob))%4)
    glb=struct.pack('<4sII',b'glTF',2,12+8+len(jb)+8+len(blob))+struct.pack('<I4s',len(jb),b'JSON')+jb+struct.pack('<I4s',len(blob),b'BIN\0')+blob
    (path/(name+'.glb')).write_bytes(glb)
    bm=bmesh.new(); bm.from_mesh(me)
    stat={'triangles':len(me.loop_triangles),'vertices':len(me.vertices),'polygons':len(me.polygons),'quads':sum(len(p.vertices)==4 for p in me.polygons),'boundary_edges':sum(e.is_boundary for e in bm.edges),'nonmanifold_edges':sum(not e.is_manifold for e in bm.edges),'zero_area_faces':sum(f.calc_area()<1e-14 for f in bm.faces),'signed_volume_m3':bm.calc_volume(signed=True)}
    bm.free(); return stat

def export_open_family():
    if not bpy.data.filepath:raise RuntimeError('Open and save a supplied source blend file first.')
    native=Path(bpy.data.filepath).resolve()
    root=native.parent.parent if native.parent.name=='source' else native.parent
    target=root/'exports';target.mkdir(exist_ok=True)
    manifest_path=target/'icons.json'
    manifest=json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    count=0
    for parent in bpy.context.scene.objects:
        if parent.type!='EMPTY' or 'desktop_id' not in parent:continue
        id=parent['desktop_id'];files=[]
        for ob in parent.children:
            if ob.type!='MESH':continue
            role=ob.get('colour_role')
            if role not in ('light','mid','dark','accent','glass'):continue
            dg=bpy.context.evaluated_depsgraph_get()
            mesh=bpy.data.meshes.new_from_object(ob.evaluated_get(dg),depsgraph=dg)
            transform=parent.matrix_world.inverted()@ob.matrix_world
            mesh.transform(transform);mesh.update()
            color=(.88,.88,.90,1)
            if ob.data.materials:
                material=ob.data.materials[0]
                if material and material.use_nodes:
                    bsdf=next((n for n in material.node_tree.nodes if n.type=='BSDF_PRINCIPLED'),None)
                    if bsdf:color=tuple(bsdf.inputs['Base Color'].default_value)
            COLORS[role]=color
            filename=id+'_shape_'+role
            export_part(filename,role,mesh,target)
            files.append(filename+'.glb');bpy.data.meshes.remove(mesh)
        manifest[id]=files;count+=1
    aliases_path=root/'aliases.json'
    if aliases_path.exists():
        for alias,master in json.loads(aliases_path.read_text()).get('included',{}).items():
            if master in manifest:manifest[alias]=manifest[master]
    manifest_path.write_text(json.dumps(dict(sorted(manifest.items())),indent=2)+'\n')
    print('Exported',count,'icons as GLB parts to',target)
if __name__=='__main__':export_open_family()
