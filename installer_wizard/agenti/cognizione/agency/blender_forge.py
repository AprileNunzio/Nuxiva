import ast
import logging
import re

from agenti.brain import llm

log = logging.getLogger("nuxiva.agency.blender_forge")

FORGE_TOKENS = 3400
ALLOWED_IMPORTS = frozenset({"math", "mathutils"})
FORBIDDEN_NAMES = frozenset({
    "open", "eval", "exec", "compile", "__import__", "getattr", "setattr", "delattr",
    "globals", "locals", "vars", "input", "breakpoint", "os", "sys", "subprocess",
    "socket", "shutil", "pathlib", "urllib", "http", "ctypes", "pickle", "importlib",
})
FORBIDDEN_OPS = frozenset({"wm", "script", "preferences", "export_scene", "export_mesh", "import_scene", "import_mesh"})

NUXIVA_PRELUDE = """import bpy, bmesh, json, math, mathutils
bpy.ops.wm.read_factory_settings(use_empty=True)
_ROOT = bpy.context.scene.collection
_GROUPS = {}
_MATS = {}
PARTS_META = []
_SEQ = 0

def _col(name):
    key = str(name or "Assembly")[:48]
    if key not in _GROUPS:
        c = bpy.data.collections.new(key)
        _ROOT.children.link(c)
        _GROUPS[key] = c
    return _GROUPS[key]

def _rgba(color):
    if isinstance(color, (list, tuple)) and len(color) >= 3:
        return (float(color[0]), float(color[1]), float(color[2]), 1.0)
    h = str(color or "#9aa4b2").lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    if len(h) == 6:
        return (int(h[0:2], 16) / 255.0, int(h[2:4], 16) / 255.0, int(h[4:6], 16) / 255.0, 1.0)
    return (0.6, 0.64, 0.7, 1.0)

def mat(name, color="#8a96a6", metallic=0.82, roughness=0.26, coat=0.35, emission=None, emission_strength=0.0):
    key = str(name or "mat")[:48]
    if key in _MATS:
        return _MATS[key]
    m = bpy.data.materials.new(name=key)
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = _rgba(color)
        bsdf.inputs["Metallic"].default_value = max(0.0, min(1.0, float(metallic)))
        bsdf.inputs["Roughness"].default_value = max(0.04, min(1.0, float(roughness)))
        if "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = max(0.0, min(1.0, float(coat)))
        if "Coat Roughness" in bsdf.inputs:
            bsdf.inputs["Coat Roughness"].default_value = 0.08
        if emission and float(emission_strength) > 0.0:
            if "Emission Color" in bsdf.inputs:
                bsdf.inputs["Emission Color"].default_value = _rgba(emission)
            if "Emission Strength" in bsdf.inputs:
                bsdf.inputs["Emission Strength"].default_value = max(3.5, min(12.0, float(emission_strength)))
    _MATS[key] = m
    return m

def _register(obj, label, group, info, material, bevel=0.0, subsurf=0, solidify=0.0):
    global _SEQ
    _SEQ += 1
    clean = "".join(c if c.isalnum() or c in "_-" else "_" for c in str(label or f"part_{_SEQ}"))[:48]
    obj.name = f"{_SEQ:02d}_{clean}"
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if solidify > 0.0002:
        mod = obj.modifiers.new(name="Solidify", type="SOLIDIFY")
        mod.thickness = float(solidify)
        mod.offset = 0.0
    if bevel > 0.0002:
        mod = obj.modifiers.new(name="Bevel", type="BEVEL")
        mod.width = float(bevel)
        mod.segments = 2
        mod.limit_method = "ANGLE"
    if subsurf > 0:
        mod = obj.modifiers.new(name="Subsurf", type="SUBSURF")
        mod.levels = min(2, int(subsurf))
        mod.render_levels = min(2, int(subsurf))
    for poly in obj.data.polygons:
        poly.use_smooth = True
    if material is not None:
        obj.data.materials.clear()
        obj.data.materials.append(material)
    col = _col(group)
    for old in list(obj.users_collection):
        old.objects.unlink(obj)
    col.objects.link(obj)
    PARTS_META.append({"name": obj.name, "label": str(label or obj.name)[:64], "group": str(group or "Assembly")[:48], "info": str(info or "")[:180]})
    return obj

def _mirror_copy(obj, label, group, info, material, bevel=0.0, subsurf=0, solidify=0.0):
    if abs(obj.location.x) < 0.015:
        return None
    dup = obj.copy()
    dup.data = obj.data.copy()
    _ROOT.objects.link(dup)
    dup.location = (-obj.location.x, obj.location.y, obj.location.z)
    dup.rotation_euler = (obj.rotation_euler.x, -obj.rotation_euler.y, -obj.rotation_euler.z)
    dup.scale = (-1.0, 1.0, 1.0)
    bm = bmesh.new()
    bm.from_mesh(dup.data)
    bmesh.ops.scale(bm, vec=(-1.0, 1.0, 1.0), verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(dup.data)
    bm.free()
    dup.scale = (1.0, 1.0, 1.0)
    return _register(dup, f"{label}_L", group, info, material, bevel=bevel, subsurf=subsurf, solidify=solidify)

def _rot(rot):
    return (math.radians(rot[0]), math.radians(rot[1]), math.radians(rot[2]))

def _new_mesh_obj(name, bm, loc, rot):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    _ROOT.objects.link(obj)
    obj.location = tuple(float(v) for v in loc)
    obj.rotation_euler = _rot(rot)
    return obj

def armor_plate(name, size=(0.24, 0.022, 0.28), loc=(0, 0, 0), rot=(0, 0, 0), curve=0.16, taper=0.14, mat=None, group="Armor", info="", mirror_x=False, subsurf=1, width=None, height=None, thickness=None):
    sx = max(0.015, float(width if width is not None else size[0]))
    sy = max(0.006, min(0.035, float(thickness if thickness is not None else size[1])))
    sz = max(0.015, float(height if height is not None else size[2]))
    cv = max(-0.22, min(0.22, float(curve)))
    tp = max(-0.35, min(0.35, float(taper)))
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=8, y_segments=8, size=0.5)
    for v in bm.verts:
        nx = v.co.x * 2.0
        nz = v.co.y * 2.0
        x = nx * (sx * 0.5) * (1.0 - tp * nz)
        z = nz * (sz * 0.5)
        y = cv * sx * ((nx * nx) * 0.72 + (nz * nz) * 0.28)
        v.co = mathutils.Vector((x, y, z))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = _new_mesh_obj(name, bm, loc, rot)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, mat, bevel=min(0.004, sy * 0.25), subsurf=subsurf, solidify=sy)
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat, bevel=min(0.004, sy * 0.25), subsurf=subsurf, solidify=sy)
    return res

def sculpted_dome(name, size=(0.20, 0.24, 0.26), loc=(0, 0, 0), rot=(0, 0, 0), mat=None, group="Shell", info="", mirror_x=False):
    sx, sy, sz = max(0.01, float(size[0])), max(0.01, float(size[1])), max(0.01, float(size[2]))
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=24, v_segments=14, radius=0.5)
    bmesh.ops.scale(bm, vec=(sx, sy, sz), verts=bm.verts)
    obj = _new_mesh_obj(name, bm, loc, rot)
    res = _register(obj, f"{name}_R" if (mirror_x and abs(obj.location.x) >= 0.015) else name, group, info, mat)
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat)
    return res

def panel_box(name, size=(0.14, 0.1, 0.12), loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.004, mat=None, group="Chassis", info="", mirror_x=False):
    sx, sy, sz = max(0.005, float(size[0])), max(0.005, float(size[1])), max(0.005, float(size[2]))
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=(sx, sy, sz), verts=bm.verts)
    obj = _new_mesh_obj(name, bm, loc, rot)
    bev = min(float(bevel), min(sx, sy, sz) * 0.22)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, mat, bevel=bev)
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat, bevel=bev)
    return res

def tapered_limb(name, r_top=0.07, r_bot=0.055, length=0.32, loc=(0, 0, 0), rot=(0, 0, 0), mat=None, group="Structure", info="", mirror_x=False):
    rt, rb, ln = max(0.004, float(r_top)), max(0.004, float(r_bot)), max(0.01, float(length))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=32, radius1=rb, radius2=rt, depth=ln)
    obj = _new_mesh_obj(name, bm, loc, rot)
    bev = min(0.005, min(rt, rb) * 0.18)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, mat, bevel=bev)
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat, bevel=bev)
    return res

def ribbed_cylinder(name, radius=0.06, height=0.22, loc=(0, 0, 0), rot=(0, 0, 0), ribs=5, rib_depth=0.14, mat=None, group="Structure", info="", mirror_x=False):
    r, h = max(0.005, float(radius)), max(0.01, float(height))
    n = max(2, min(14, int(ribs)))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=32, radius1=r * 0.88, radius2=r * 0.88, depth=h)
    step = h / (n + 1)
    for i in range(n):
        z = -h * 0.5 + step * (i + 1)
        ret = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=32, radius1=r * (1.0 + float(rib_depth)), radius2=r * (1.0 + float(rib_depth)), depth=step * 0.42)
        bmesh.ops.translate(bm, verts=ret["verts"], vec=(0.0, 0.0, z))
    obj = _new_mesh_obj(name, bm, loc, rot)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, mat, bevel=min(0.0025, step * 0.12))
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat, bevel=min(0.0025, step * 0.12))
    return res

def servo_joint(name, radius=0.055, width=0.07, loc=(0, 0, 0), rot=(0, 90, 0), housing_mat=None, accent_mat=None, group="Actuators", info="", mirror_x=False):
    r, w = max(0.006, float(radius)), max(0.008, float(width))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=28, radius1=r, radius2=r, depth=w)
    obj = _new_mesh_obj(name, bm, loc, rot)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, housing_mat, bevel=min(0.004, r * 0.12))
    if mirror_x:
        _mirror_copy(obj, name, group, info, housing_mat, bevel=min(0.004, r * 0.12))
    if accent_mat is not None:
        bm2 = bmesh.new()
        bmesh.ops.create_cone(bm2, cap_ends=True, cap_tris=False, segments=24, radius1=r * 0.62, radius2=r * 0.62, depth=w * 1.18)
        obj2 = _new_mesh_obj(f"{name}_core", bm2, loc, rot)
        _register(obj2, f"{name}_cap_R" if mirror_x else f"{name}_cap", group, info, accent_mat, bevel=min(0.003, r * 0.1))
        if mirror_x:
            _mirror_copy(obj2, f"{name}_cap", group, info, accent_mat, bevel=min(0.003, r * 0.1))
    return res

def ring_reactor(name, radius=0.068, depth=0.035, loc=(0, -0.14, 1.32), rot=(90, 0, 0), housing_mat=None, glow_mat=None, segments=10, group="Core", info=""):
    r, d = max(0.01, float(radius)), max(0.006, float(depth))
    bpy.ops.mesh.primitive_torus_add(major_segments=48, minor_segments=18, major_radius=r, minor_radius=r * 0.18, location=loc, rotation=_rot(rot))
    bezel = bpy.context.active_object
    _register(bezel, name, group, info, housing_mat)
    bpy.ops.mesh.primitive_torus_add(major_segments=48, minor_segments=16, major_radius=r * 0.72, minor_radius=r * 0.13, location=loc, rotation=_rot(rot))
    glow = bpy.context.active_object
    _register(glow, f"{name}_plasma", group, info, glow_mat)
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=32, radius1=r * 0.42, radius2=r * 0.38, depth=d)
    core = _new_mesh_obj(f"{name}_core", bm, loc, rot)
    _register(core, f"{name}_core", group, info, glow_mat, bevel=min(0.003, d * 0.15))
    n = max(4, min(16, int(segments)))
    bm_f = bmesh.new()
    for i in range(n):
        ang = (2.0 * math.pi * i) / n
        ret = bmesh.ops.create_cube(bm_f, size=1.0)
        bmesh.ops.scale(bm_f, vec=(r * 0.24, r * 0.09, d * 1.1), verts=ret["verts"])
        bmesh.ops.rotate(bm_f, verts=ret["verts"], cent=(0, 0, 0), matrix=mathutils.Matrix.Rotation(ang, 3, "Z"))
        bmesh.ops.translate(bm_f, verts=ret["verts"], vec=(math.cos(ang) * r * 0.84, math.sin(ang) * r * 0.84, 0.0))
    fins = _new_mesh_obj(f"{name}_coils", bm_f, loc, rot)
    return _register(fins, f"{name}_coils", group, info, housing_mat, bevel=0.0015)

def pipe_or_cable(name, points, radius=0.012, mat=None, group="Wiring", info="", mirror_x=False):
    pts = [tuple(float(v) for v in p) for p in points if len(p) >= 3]
    if len(pts) < 2:
        return None
    def _build(p_list, tag):
        curve = bpy.data.curves.new(tag, type="CURVE")
        curve.dimensions = "3D"
        curve.bevel_depth = max(0.002, float(radius))
        curve.bevel_resolution = 6
        spline = curve.splines.new("POLY")
        spline.points.add(len(p_list) - 1)
        for idx, pt in enumerate(p_list):
            spline.points[idx].co = (pt[0], pt[1], pt[2], 1.0)
        obj = bpy.data.objects.new(tag, curve)
        _ROOT.objects.link(obj)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.ops.object.convert(target="MESH")
        return _register(bpy.context.active_object, tag, group, info, mat)
    res = _build(pts, f"{name}_R" if mirror_x else name)
    if mirror_x:
        _build([(-p[0], p[1], p[2]) for p in pts], f"{name}_L")
    return res

def bolt_ring(name, center=(0, 0, 0), radius=0.06, count=8, bolt_r=0.004, rot=(0, 0, 0), mat=None, group="Fasteners", info="", mirror_x=False):
    n = max(3, min(24, int(count)))
    r, br = max(0.005, float(radius)), max(0.0015, float(bolt_r))
    bm = bmesh.new()
    for i in range(n):
        ang = (2.0 * math.pi * i) / n
        ret = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=6, radius1=br, radius2=br, depth=br * 1.4)
        bmesh.ops.translate(bm, verts=ret["verts"], vec=(math.cos(ang) * r, math.sin(ang) * r, 0.0))
    obj = _new_mesh_obj(name, bm, center, rot)
    res = _register(obj, f"{name}_R" if mirror_x else name, group, info, mat)
    if mirror_x:
        _mirror_copy(obj, name, group, info, mat)
    return res
"""

NUXIVA_EXPORT = """
bpy.context.view_layer.update()
_EXPORT_META = []
for item in PARTS_META:
    obj = bpy.data.objects.get(item["name"])
    if obj and obj.type == "MESH":
        corners = [obj.matrix_world @ mathutils.Vector(b) for b in obj.bound_box]
        cx = sum(c.x for c in corners) / 8.0
        cy = sum(c.y for c in corners) / 8.0
        cz = sum(c.z for c in corners) / 8.0
        item["at"] = [round(cx * 100.0, 2), round(cz * 100.0, 2), round(-cy * 100.0, 2)]
        _EXPORT_META.append(item)
with open("__META__", "w", encoding="utf-8") as _mf:
    json.dump(_EXPORT_META, _mf, ensure_ascii=False)
if hasattr(bpy.ops.wm, "stl_export"):
    bpy.ops.wm.stl_export(filepath="__STL__")
else:
    bpy.ops.export_mesh.stl(filepath="__STL__")
if hasattr(bpy.ops.wm, "obj_export"):
    bpy.ops.wm.obj_export(filepath="__OBJ__")
else:
    bpy.ops.export_scene.obj(filepath="__OBJ__")
bpy.ops.export_scene.gltf(filepath="__GLB__", export_format="GLB", export_apply=True)
"""

SYSTEM = (
    "You are a senior 3D Industrial & Mechanical CAD Engineer writing procedural Blender 4.3 Python scripts. "
    "Output ONLY raw executable Python code (no markdown fences, no explanations, no comments, no imports except math). "
    "The following high-level PBR CAD builders are ALREADY defined and ready to call:\n"
    "- mat(name, color='#hex', metallic=0.88, roughness=0.20, coat=0.6, emission=None, emission_strength=0.0)\n"
    "- sculpted_dome(name, size=(width_X, depth_Y, height_Z), loc=(x,y,z), rot=(rx,ry,rz), mat=m, group='...', info='...', mirror_x=False)\n"
    "- armor_plate(name, size=(width_X, thickness_Y, height_Z), loc=(x,y,z), rot=(rx,ry,rz), curve=0.16, taper=0.14, mat=m, group='...', info='...', mirror_x=False, subsurf=1)  [NOTE: thickness_Y is thin shell 0.015..0.032 m!]\n"
    "- panel_box(name, size=(width_X, depth_Y, height_Z), loc=(x,y,z), rot=(rx,ry,rz), bevel=0.005, mat=m, group='...', info='...', mirror_x=False)\n"
    "- tapered_limb(name, r_top=..., r_bot=..., length=..., loc=(x,y,z), rot=(rx,ry,rz), mat=m, group='...', info='...', mirror_x=False)\n"
    "- ribbed_cylinder(name, radius=..., height=..., loc=(x,y,z), rot=(rx,ry,rz), ribs=6, rib_depth=0.12, mat=m, group='...', info='...', mirror_x=False)\n"
    "- servo_joint(name, radius=..., width=..., loc=(x,y,z), rot=(rx,ry,rz), housing_mat=m1, accent_mat=m2, group='...', info='...', mirror_x=False)\n"
    "- ring_reactor(name, radius=..., depth=..., loc=(x,y,z), rot=(rx,ry,rz), housing_mat=m1, glow_mat=m2, segments=10, group='...', info='...')\n"
    "- pipe_or_cable(name, points=[(x,y,z), ...], radius=0.01, mat=m, group='...', info='...', mirror_x=False)\n"
    "- bolt_ring(name, center=(x,y,z), radius=..., count=8, bolt_r=0.004, rot=(rx,ry,rz), mat=m, group='...', info='...', mirror_x=False)\n"
    "COORDINATE SYSTEM: real-world meters, Blender Z-up (+Z is up, -Y is front facing viewer, +X is right side). "
    "Use mirror_x=True for ALL symmetric left/right components (place at +X > 0). "
    "ANATOMICAL / REALISTIC SCALE: For humanoid armor/exoskeletons (height 1.85m along +Z): "
    "boots z=0.05 (x=0.12), shins z=0.30, knees z=0.52, thighs z=0.74, pelvis z=0.96, waist/abs z=1.12, "
    "chest/torso z=1.34 (inner core width 0.34, depth 0.22, height 0.34; front curved chest plate at y=-0.12, back plate at y=+0.12), "
    "Arc Reactor on front chest at loc=(0, -0.145, 1.35), rot=(90, 0, 0), radius=0.055; "
    "shoulders at (0.24, 0, 1.44) using sculpted_dome + servo_joint, upper arms (0.26, 0, 1.24), elbows (0.27, 0, 1.06), "
    "forearms (0.28, -0.04, 0.88), repulsor gauntlets (0.29, -0.06, 0.72); neck (0, 0, 1.54); "
    "helmet at (0, 0, 1.69) using sculpted_dome(size=(0.19, 0.23, 0.24)) + curved gold faceplate at (0, -0.115, 1.68) + glowing cyan eye slits at (0.038, -0.122, 1.70, mirror_x=True). "
    "For engines/machines/vehicles/drones, use equally accurate real-world proportions with connected sub-assemblies. "
    "COLORS & PBR: Use rich deep industrial tones (e.g. anodized crimson '#8e0e14', brushed titanium-gold '#d4a23a', dark gunmetal '#1c2430', bright cyan emission '#55f2ff' with emission_strength=6.0)."
)


class UnsafeBlenderCode(ValueError):
    pass


def extract_code(raw: str) -> str:
    text = str(raw or "").strip()
    fence = re.search(r"```(?:python|py)?\s*\n(.*?)```", text, re.S | re.I)
    if fence:
        text = fence.group(1).strip()
    return text


def validate_blender_code(code: str) -> None:
    if not code or len(code) > 40_000:
        raise UnsafeBlenderCode("empty_or_oversized_code")
    try:
        tree = ast.parse(code)
    except SyntaxError as exc:
        raise UnsafeBlenderCode(f"syntax_error:{exc.lineno}:{exc.msg}") from exc
    for node in ast.walk(tree):
        if isinstance(node, ast.While):
            raise UnsafeBlenderCode("while_loop_forbidden")
        if isinstance(node, ast.Import):
            for alias in node.names:
                if alias.name.split(".")[0] not in ALLOWED_IMPORTS:
                    raise UnsafeBlenderCode(f"forbidden_import:{alias.name}")
        elif isinstance(node, ast.ImportFrom):
            mod = (node.module or "").split(".")[0]
            if mod not in ALLOWED_IMPORTS:
                raise UnsafeBlenderCode(f"forbidden_import:{mod}")
        elif isinstance(node, ast.Name) and (node.id in FORBIDDEN_NAMES or node.id.startswith("__")):
            raise UnsafeBlenderCode(f"forbidden_name:{node.id}")
        elif isinstance(node, ast.Attribute):
            if node.attr.startswith("__") or node.attr in FORBIDDEN_OPS:
                raise UnsafeBlenderCode(f"forbidden_attr:{node.attr}")


def assemble_script(body_code: str) -> str:
    validate_blender_code(body_code)
    return NUXIVA_PRELUDE + "\n" + body_code.strip() + "\n" + NUXIVA_EXPORT


def _lang_name(lang: str) -> str:
    return {"it": "Italian", "en": "English", "fr": "French", "es": "Spanish"}.get(lang, "Italian")


def _prompt(subject: str, lang: str, detail_level: int, previous_error: str = "") -> str:
    target_parts = "18-24" if detail_level <= 1 else ("24-32" if detail_level == 2 else "30-42")
    base = (
        f"Design an ultra-detailed, photorealistic, physically proportioned Blender 4.3 3D CAD assembly for:\n"
        f"SUBJECT: {subject}\n"
        f"DETAIL LEVEL: {detail_level}/3 (create {target_parts} distinct sculpted parts across logical sub-assemblies).\n"
        f"LANGUAGE for part labels, groups, and technical info: {_lang_name(lang)}.\n"
        "Ensure all parts connect seamlessly with no floating disconnected pieces, accurate proportions in meters, "
        "curved sculpted outer panels over an inner mechanical/structural chassis, joints/actuators, cables/pipes, "
        "bolt rings, and glowing emissive elements (LEDs/optics/cores/screens) where realistic. "
        "Return ONLY valid Python code calling the pre-defined builders."
    )
    if previous_error:
        base += f"\n\nYour previous script failed with error:\n{previous_error[:600]}\nFix it and return the complete corrected Python script."
    return base


async def forge_blender_script(subject: str, lang: str = "it", detail_level: int = 3, previous_error: str = "") -> tuple[str, str]:
    raw = await llm.generate(
        _prompt(subject, lang, detail_level, previous_error),
        max_tokens=FORGE_TOKENS,
        temperature=0.25,
        kind="deep",
        system=SYSTEM,
    )
    body = extract_code(str(raw or ""))
    full = assemble_script(body)
    return body, full
