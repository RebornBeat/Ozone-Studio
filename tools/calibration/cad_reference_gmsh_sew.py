import sys, gmsh
gmsh.initialize(); gmsh.option.setNumber("General.Verbosity", 0)
for f in sys.argv[1:]:
    for rel in (1e-6, 1e-5, 1e-4, 1e-3):
        gmsh.clear(); gmsh.model.occ.importShapes(f); gmsh.model.occ.synchronize()
        b = gmsh.model.getBoundingBox(-1, -1); tol = rel * sum((b[i + 3] - b[i]) ** 2 for i in range(3)) ** 0.5
        gmsh.model.occ.healShapes(tolerance=tol, sewFaces=True, makeSolids=True); gmsh.model.occ.synchronize()
        v = [gmsh.model.occ.getMass(3, t) for _, t in gmsh.model.getEntities(3)]
        free = 0
        for _, c in gmsh.model.getEntities(1):
            up, _ = gmsh.model.getAdjacencies(1, c); free += len(up) == 1
        print(f.rsplit("/", 1)[-1], f"tol={tol:.3g} faces {len(gmsh.model.getEntities(2))} solids {len(v)} volumes {[round(x, 6) for x in v]} edges-on-one-face {free}")
        if v: break
gmsh.finalize()
