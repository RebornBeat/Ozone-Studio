import bpy, bmesh, sys, json
out=sys.argv[sys.argv.index("--")+1]
def fresh(): bpy.ops.wm.read_factory_settings(use_empty=True)
def export(name):
    bpy.ops.wm.obj_export(filepath=f"{out}/{name}.obj", export_selected_objects=True, export_materials=False, export_normals=False, export_uv=False, forward_axis='Y', up_axis='Z')
def truth(name):
    o=bpy.context.active_object; me=o.data; bm=bmesh.new(); bm.from_mesh(me)
    t={"faces":len(me.polygons),"tris":sum(1 for p in me.polygons if len(p.vertices)==3),"quads":sum(1 for p in me.polygons if len(p.vertices)==4),"ngons":sum(1 for p in me.polygons if len(p.vertices)>4),
       "verts":len(me.vertices),"nonmanifold_edges":sum(1 for e in bm.edges if not e.is_manifold),"boundary_edges":sum(1 for e in bm.edges if e.is_boundary)}
    json.dump(t,open(f"{out}/{name}.truth.json","w")); bm.free()
def sel(o): bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active=o
# 1) UV sphere: quads + triangle fans at the poles
fresh(); bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=1); sel(bpy.context.active_object); truth("sphere"); export("sphere")
# 2) subdivided cube (all quads, regular except 8 corner poles)
fresh(); bpy.ops.mesh.primitive_cube_add(size=2); o=bpy.context.active_object; m=o.modifiers.new("s",'SUBSURF'); m.levels=2; bpy.ops.object.modifier_apply(modifier="s"); sel(o); truth("subcube"); export("subcube")
# 3) deliberately bad: cube + random vertex nudges (asymmetry) + one n-gon via dissolve
fresh(); bpy.ops.mesh.primitive_cube_add(size=2); o=bpy.context.active_object
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.subdivide(number_cuts=3); bpy.ops.object.mode_set(mode='OBJECT')
me=o.data
import random; random.seed(4)
for v in me.vertices[:15]: v.co.x += random.uniform(-0.12,0.12); v.co.z += random.uniform(-0.12,0.12)
bm=bmesh.new(); bm.from_mesh(me); bm.faces.ensure_lookup_table(); bmesh.ops.dissolve_faces(bm, faces=[bm.faces[3], bm.faces[4]]) if False else None
bmesh.ops.dissolve_edges(bm, edges=[e for e in bm.edges if e.index in (10,11,12)], use_verts=False)
bm.to_mesh(me); bm.free(); sel(o); truth("messy"); export("messy")
# 4) open plane (boundary edges, not watertight)
fresh(); bpy.ops.mesh.primitive_grid_add(x_subdivisions=8, y_subdivisions=8, size=4); sel(bpy.context.active_object); truth("grid"); export("grid")
print("GEN_DONE")
