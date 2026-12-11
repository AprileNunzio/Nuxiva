import json
import os

import unreal

LIMIT = 4000
MAX_JOB = 8 * 1024 * 1024
SHAPES = {
    "cube": "/Engine/BasicShapes/Cube.Cube",
    "sphere": "/Engine/BasicShapes/Sphere.Sphere",
    "cylinder": "/Engine/BasicShapes/Cylinder.Cylinder",
    "cone": "/Engine/BasicShapes/Cone.Cone",
    "plane": "/Engine/BasicShapes/Plane.Plane",
}
BASE_MATERIAL = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"
LIGHTS = {"directional": unreal.DirectionalLight, "spot": unreal.SpotLight, "point": unreal.PointLight, "area": unreal.RectLight}


def project_root():
    return os.path.realpath(unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()))


def load_job(work):
    path = os.path.realpath(os.environ.get("NUXIVA_JOB", ""))
    if os.path.dirname(path) != work or not os.path.isfile(path) or os.path.getsize(path) > MAX_JOB:
        raise ValueError("job.path")
    with open(path, encoding="utf-8") as handle:
        job = json.load(handle)
    if job.get("version") != 1:
        raise ValueError("job.version")
    return job


def game_path(raw):
    if not isinstance(raw, str) or not raw.startswith("/Game/") or ".." in raw or "\\" in raw:
        raise ValueError("asset.path")
    return raw


def vec(values, scale=1.0):
    if not isinstance(values, list) or len(values) != 3:
        raise ValueError("vector")
    return unreal.Vector(float(values[0]) * scale, float(values[1]) * scale, float(values[2]) * scale)


def color(values):
    return unreal.LinearColor(float(values[0]), float(values[1]), float(values[2]), 1.0)


def material(tools, folder, item):
    instance = tools.create_asset(item["name"] + "_Mat", folder, unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
    unreal.MaterialEditingLibrary.set_material_instance_parent(instance, unreal.EditorAssetLibrary.load_asset(BASE_MATERIAL))
    unreal.MaterialEditingLibrary.set_material_instance_vector_parameter_value(instance, "Color", color(item["color"]))
    unreal.EditorAssetLibrary.save_loaded_asset(instance)
    return instance


def build_scene(job, result):
    level = game_path(job["path"])
    folder = level + "_Materials"
    levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    actors = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    tools = unreal.AssetToolsHelpers.get_asset_tools()
    if not levels.new_level(level):
        raise RuntimeError("level.create")
    for item in job["objects"]:
        mesh = SHAPES.get(item["shape"])
        if mesh is None:
            raise ValueError("shape")
        rotation = unreal.MathLibrary.make_rot_from_xz(vec(item["x_axis"]), vec(item["forward"]))
        actor = actors.spawn_actor_from_class(unreal.StaticMeshActor, vec(item["position"]), rotation)
        actor.set_actor_label(item["name"])
        actor.set_actor_scale3d(vec(item["scale"]))
        component = actor.static_mesh_component
        component.set_static_mesh(unreal.EditorAssetLibrary.load_asset(mesh))
        component.set_material(0, material(tools, folder, item))
    for index, item in enumerate(job["lights"]):
        cls = LIGHTS.get(item["kind"], unreal.PointLight)
        rotation = unreal.MathLibrary.make_rot_from_x(vec(item["direction"]))
        actor = actors.spawn_actor_from_class(cls, vec(item["position"]), rotation)
        actor.set_actor_label("Light_%d" % index)
        actor.light_component.set_intensity(float(item["intensity"]))
        actor.light_component.set_light_color(color(item["color"]))
    camera = job["camera"]
    eye = vec(camera["position"])
    look = unreal.MathLibrary.find_look_at_rotation(eye, vec(camera["target"]))
    actor = actors.spawn_actor_from_class(unreal.CameraActor, eye, look)
    actor.set_actor_label("Camera")
    actor.camera_component.set_field_of_view(float(camera["fov"]))
    if not levels.save_current_level():
        raise RuntimeError("level.save")
    result.update(ok=True, path=level, count=len(job["objects"]))


def inspect(job, result):
    levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    if not levels.load_level(game_path(job["path"])):
        raise RuntimeError("level.load")
    items = []
    for actor in unreal.get_editor_subsystem(unreal.EditorActorSubsystem).get_all_level_actors()[:LIMIT]:
        items.append("%s|%s" % (actor.get_actor_label(), actor.get_class().get_name()))
    result.update(ok=True, path=job["path"], count=len(items), items=items)


def import_asset(job, root, result):
    source = os.path.realpath(os.path.join(root, job.get("source", "")))
    if not source.startswith(root + os.sep) or not os.path.isfile(source):
        raise ValueError("import.source")
    task = unreal.AssetImportTask()
    task.filename = source
    task.destination_path = game_path(job["path"])
    task.automated = True
    task.save = True
    task.replace_existing = False
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    imported = list(task.imported_object_paths or [])
    result.update(ok=bool(imported), path=job["path"], count=len(imported), items=imported[:LIMIT])


def main():
    root = project_root()
    work = os.path.join(root, ".nuxiva")
    result = {"ok": False, "error": "", "path": "", "count": 0, "items": []}
    try:
        job = load_job(work)
        if job["op"] == "build_scene":
            build_scene(job, result)
        elif job["op"] == "inspect":
            inspect(job, result)
        elif job["op"] == "import":
            import_asset(job, root, result)
        else:
            raise ValueError("job.op")
    except Exception as error:
        result.update(ok=False, error="%s: %s" % (type(error).__name__, str(error)[:300]))
    os.makedirs(work, exist_ok=True)
    with open(os.path.join(work, "result.json"), "w", encoding="utf-8") as handle:
        json.dump(result, handle)


main()
