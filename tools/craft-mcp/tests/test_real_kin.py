import math, os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import kin

URDF = os.path.expanduser("~/ozone-data/real/robot/r2d2_07-physics.urdf")

def hom(xyz, rpy):
    r, p, y = rpy
    Rx = np.array([[1, 0, 0], [0, math.cos(r), -math.sin(r)], [0, math.sin(r), math.cos(r)]])
    Ry = np.array([[math.cos(p), 0, math.sin(p)], [0, 1, 0], [-math.sin(p), 0, math.cos(p)]])
    Rz = np.array([[math.cos(y), -math.sin(y), 0], [math.sin(y), math.cos(y), 0], [0, 0, 1]])
    T = np.eye(4); T[:3, :3] = Rz @ Ry @ Rx; T[:3, 3] = xyz; return T

class T(unittest.TestCase):
    def test_rpy_is_a_proper_rotation_matching_an_independent_implementation(self):
        self.assertTrue(np.allclose(kin.rpy(0, 0, 0), np.eye(3)), "rpy(0,0,0) must be the identity (it was not: bug found on real R2D2 data)")
        for r, p_, y in ((0.3, -0.7, 1.2), (1.5, 0.2, -2.0), (-0.4, 1.1, 0.9)):
            R = kin.rpy(r, p_, y)
            self.assertTrue(np.allclose(R @ R.T, np.eye(3), atol=1e-9)); self.assertAlmostEqual(np.linalg.det(R), 1.0, places=9)
            self.assertTrue(np.allclose(R, hom([0, 0, 0], (r, p_, y))[:3, :3], atol=1e-9))

    def test_urdf_default_axis_is_x(self):
        import tempfile
        t = '<robot name="r"><link name="a"/><link name="b"/><joint name="j" type="prismatic"><parent link="a"/><child link="b"/><limit lower="0" upper="1" effort="1" velocity="1"/></joint></robot>'
        with tempfile.NamedTemporaryFile("w", suffix=".urdf", delete=False) as f: f.write(t)
        j = kin.parse_urdf(f.name)[0]; os.unlink(f.name)
        self.assertEqual(j["axis"], [1.0, 0.0, 0.0])

    def test_a_branching_tree_is_not_a_serial_chain(self):
        mk = lambda n, p, c, x: {"name": n, "type": "revolute", "parent": p, "child": c, "origin_xyz": [x, 0, 0], "origin_rpy": [0, 0, 0], "axis": [0, 0, 1], "limits": [-1, 1]}
        joints = [mk("a", "base", "l1", 1.0), mk("b", "base", "l2", 5.0), mk("c", "l1", "l3", 1.0)]
        roots, chains = kin.urdf_chains(joints)
        self.assertEqual(roots, ["base"])
        self.assertEqual(sorted((l, len(js)) for l, js in chains), [("l2", 1), ("l3", 2)])

    @unittest.skipUnless(os.path.exists(URDF), "real R2D2 URDF not present")
    def test_real_r2d2_tree_and_independent_forward_kinematics(self):
        r = kin.study(URDF)
        t = r["tree"]
        self.assertEqual(sorted(t["leaf_links"]), sorted(["right_front_wheel", "right_back_wheel", "left_front_wheel", "left_back_wheel", "left_tip", "right_tip", "box"]))
        by = {c["leaf_link"]: c for c in t["chains"]}
        self.assertEqual(by["left_tip"]["dof"], 2)            # gripper_extension (prismatic) + left_gripper_joint (revolute)
        self.assertEqual(by["right_front_wheel"]["dof"], 1)
        self.assertLess(r["reach_max_from_origin"], 2.0, "a 1 m robot does not reach 3.3 m (the serial-chain defect)")
        # independent FK at the zero pose for the left tip: compose the file's own origins along the chain
        joints = {j["name"]: j for j in kin.parse_urdf(URDF)}
        M = np.eye(4)
        for n in by["left_tip"]["joints"]:
            M = M @ hom(joints[n]["origin_xyz"], joints[n]["origin_rpy"])
        self.assertTrue(np.allclose(M[:3, 3], by["left_tip"]["fk_zero_pose"], atol=1e-3), (M[:3, 3], by["left_tip"]["fk_zero_pose"]))

if __name__ == "__main__":
    unittest.main()
