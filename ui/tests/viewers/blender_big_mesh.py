# Blender's own Suzanne, subdivided to a given level, exported as OBJ; run: blender -b --python blender_big_mesh.py -- <out.obj> <levels>
import bpy, sys
out, levels = sys.argv[sys.argv.index("--") + 1], int(sys.argv[sys.argv.index("--") + 2])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_monkey_add(size=2)
o = bpy.context.active_object
m = o.modifiers.new("s", "SUBSURF"); m.levels = levels; m.render_levels = levels
bpy.ops.object.modifier_apply(modifier="s")
bpy.ops.wm.obj_export(filepath=out, export_selected_objects=True, export_materials=False, export_normals=False, export_uv=False)
print("BIG_MESH", len(o.data.polygons), "faces", len(o.data.vertices), "verts")
