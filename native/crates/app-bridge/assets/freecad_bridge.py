import json
import os

import FreeCAD
import Mesh
import Part

MAX_JOB = 8 * 1024 * 1024
LIMIT = 4000


def load():
    path = os.path.realpath(os.environ.get("NUXIVA_JOB", ""))
    work = os.path.dirname(path)
    if os.path.basename(work) != ".nuxiva" or not os.path.isfile(path) or os.path.getsize(path) > MAX_JOB:
        raise ValueError("job.path")
    with open(path, encoding="utf-8") as handle:
        job = json.load(handle)
    if job.get("version") != 1:
        raise ValueError("job.version")
    return os.path.dirname(work), work, job


def inside(root, raw):
    path = os.path.realpath(raw)
    if not path.startswith(root + os.sep):
        raise ValueError("path.escape")
    return path


def primitive(spec):
    kind = spec["type"]
    if kind == "box":
        return Part.makeBox(spec["length"], spec["width"], spec["height"])
    if kind == "cylinder":
        return Part.makeCylinder(spec["radius"], spec["height"])
    if kind == "sphere":
        return Part.makeSphere(spec["radius"])
    if kind == "cone":
        return Part.makeCone(spec["radius1"], spec["radius2"], spec["height"])
    if kind == "torus":
        return Part.makeTorus(spec["radius1"], spec["radius2"])
    raise ValueError("shape")


def describe(doc):
    items = []
    for obj in doc.Objects[:LIMIT]:
        item = {"name": obj.Name, "label": obj.Label, "type": obj.TypeId, "final": not obj.InList}
        shape = getattr(obj, "Shape", None)
        if shape is not None and not shape.isNull():
            box = shape.BoundBox
            item["volume_mm3"] = round(shape.Volume, 4)
            item["bbox_mm"] = [round(v, 4) for v in (box.XMin, box.YMin, box.ZMin, box.XMax, box.YMax, box.ZMax)]
        items.append(item)
    return items


def build(root, job):
    doc = FreeCAD.newDocument("Nuxiva")
    for solid in job["part"]["solids"]:
        obj = doc.addObject("Part::Feature", solid["name"])
        obj.Shape = primitive(solid["shape"])
        rx, ry, rz = solid["rotation_deg"]
        obj.Placement = FreeCAD.Placement(FreeCAD.Vector(*solid["position"]), FreeCAD.Rotation(rz, ry, rx))
    kinds = {"fuse": "Part::Fuse", "cut": "Part::Cut", "common": "Part::Common"}
    for op in job["part"]["booleans"]:
        obj = doc.addObject(kinds[op["kind"]], op["name"])
        obj.Base = doc.getObject(op["base"])
        obj.Tool = doc.getObject(op["tool"])
    doc.recompute()
    target = inside(root, job["path"])
    doc.saveAs(target)
    finals = [obj for obj in doc.Objects if not obj.InList]
    for raw in job["exports"]:
        path = inside(root, raw)
        if path.lower().endswith((".step", ".stp")):
            Part.export(finals, path)
        elif path.lower().endswith((".stl", ".obj")):
            Mesh.export(finals, path)
        else:
            raise ValueError("export.format")
    return {"ok": True, "path": target, "objects": describe(doc)}


def inspect(root, job):
    doc = FreeCAD.openDocument(inside(root, job["path"]))
    return {"ok": True, "path": job["path"], "objects": describe(doc)}


def main():
    result = {"ok": False}
    work = None
    try:
        root, work, job = load()
        result = build(root, job) if job["op"] == "model" else inspect(root, job) if job["op"] == "inspect" else {"ok": False, "error": "job.op"}
    except Exception as error:
        result = {"ok": False, "error": "%s: %s" % (type(error).__name__, str(error)[:300])}
    if work:
        with open(os.path.join(work, "result.json"), "w", encoding="utf-8") as handle:
            json.dump(result, handle)


main()
