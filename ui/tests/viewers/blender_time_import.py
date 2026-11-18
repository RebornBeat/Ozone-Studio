# Time Blender's own OBJ import and the equivalent counts (faces, tris/quads/ngons, boundary + non-manifold edges); run: blender -b --python blender_time_import.py -- <file.obj>
import bpy, bmesh, sys, time, json
f = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
t0 = time.time()
bpy.ops.wm.obj_import(filepath=f)
t1 = time.time()
o = bpy.context.selected_objects[0] if bpy.context.selected_objects else bpy.data.objects[0]
me = o.data
bm = bmesh.new(); bm.from_mesh(me)
nm = sum(1 for e in bm.edges if len(e.link_faces) > 2); bd = sum(1 for e in bm.edges if len(e.link_faces) == 1)
t2 = time.time()
print("BLENDER_TIMES", json.dumps({"import_s": round(t1 - t0, 3), "bmesh_counts_s": round(t2 - t1, 3), "faces": len(me.polygons), "verts": len(me.vertices), "boundary": bd, "nonmanifold": nm}))
