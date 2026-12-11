import json
import math
import os
import sys

import bpy
from mathutils import Euler, Vector

PRIMITIVES = {
    "cube": lambda: bpy.ops.mesh.primitive_cube_add(size=2.0),
    "sphere": lambda: bpy.ops.mesh.primitive_uv_sphere_add(radius=1.0, segments=48, ring_count=24),
    "cylinder": lambda: bpy.ops.mesh.primitive_cylinder_add(radius=1.0, depth=2.0, vertices=48),
    "cone": lambda: bpy.ops.mesh.primitive_cone_add(radius1=1.0, depth=2.0, vertices=48),
    "torus": lambda: bpy.ops.mesh.primitive_torus_add(major_radius=1.0, minor_radius=0.25),
    "plane": lambda: bpy.ops.mesh.primitive_plane_add(size=2.0),
}

FLAT = {"cube", "plane"}


def radians(values):
    return Euler([math.radians(v) for v in values], "XYZ")


def set_input(node, names, value):
    for name in names:
        if name in node.inputs:
            node.inputs[name].default_value = value
            return


def make_material(name, spec):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    bsdf = material.node_tree.nodes.get("Principled BSDF")
    color = (*spec["color"], 1.0)
    set_input(bsdf, ["Base Color"], color)
    set_input(bsdf, ["Metallic"], spec["metallic"])
    set_input(bsdf, ["Roughness"], spec["roughness"])
    if spec["emission"] > 0.0:
        set_input(bsdf, ["Emission Color", "Emission"], color)
        set_input(bsdf, ["Emission Strength"], spec["emission"])
    return material


def add_object(spec):
    PRIMITIVES[spec["shape"]]()
    obj = bpy.context.active_object
    obj.name = spec["name"]
    if spec["shape"] not in FLAT:
        bpy.ops.object.shade_smooth()
    obj.location = Vector(spec["location"])
    obj.rotation_euler = radians(spec["rotation_deg"])
    obj.scale = Vector(spec["scale"])
    obj.data.materials.append(make_material(spec["name"], spec["material"]))
    for key in spec["keyframes"]:
        if key["location"] is not None:
            obj.location = Vector(key["location"])
            obj.keyframe_insert("location", frame=key["frame"])
        if key["rotation_deg"] is not None:
            obj.rotation_euler = radians(key["rotation_deg"])
            obj.keyframe_insert("rotation_euler", frame=key["frame"])
        if key["scale"] is not None:
            obj.scale = Vector(key["scale"])
            obj.keyframe_insert("scale", frame=key["frame"])


def add_light(index, spec):
    data = bpy.data.lights.new(f"light_{index}", type=spec["kind"].upper())
    data.energy = spec["energy"]
    data.color = spec["color"]
    obj = bpy.data.objects.new(f"light_{index}", data)
    obj.location = Vector(spec["location"])
    obj.rotation_euler = radians(spec["rotation_deg"])
    bpy.context.scene.collection.objects.link(obj)


def add_camera(spec):
    data = bpy.data.cameras.new("camera")
    data.lens = spec["lens_mm"]
    obj = bpy.data.objects.new("camera", data)
    obj.location = Vector(spec["location"])
    direction = Vector(spec["target"]) - obj.location
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.scene.camera = obj


def set_world(spec):
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    background = world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (*spec["color"], 1.0)
    background.inputs["Strength"].default_value = spec["strength"]
    bpy.context.scene.world = world


def render(scene, **options):
    try:
        bpy.ops.render.render(**options)
    except RuntimeError:
        if not scene.cycles.use_denoising:
            raise
        scene.cycles.use_denoising = False
        bpy.ops.render.render(**options)


def configure(scene, spec, out_dir):
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = spec["samples"]
    scene.cycles.use_denoising = bool(spec["denoise"])
    scene.render.resolution_x = spec["width"]
    scene.render.resolution_y = spec["height"]
    scene.render.resolution_percentage = 100
    scene.render.fps = spec["fps"]
    scene.frame_start = spec["frame_start"]
    scene.frame_end = spec["frame_end"]
    scene.render.image_settings.file_format = "PNG"
    scene.render.use_file_extension = True
    if spec["output"] == "still":
        scene.frame_set(spec["frame_start"])
        scene.render.filepath = os.path.join(out_dir, "render")
        render(scene, write_still=True)
    elif spec["output"] == "video":
        scene.render.image_settings.file_format = "FFMPEG"
        scene.render.ffmpeg.format = "MPEG4"
        scene.render.ffmpeg.codec = "H264"
        scene.render.ffmpeg.constant_rate_factor = "HIGH"
        scene.render.use_file_extension = False
        scene.render.filepath = os.path.join(out_dir, "video.mp4")
        render(scene, animation=True)
    else:
        scene.render.filepath = os.path.join(out_dir, "frame_")
        render(scene, animation=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    with open(args[0], "r", encoding="utf-8") as handle:
        spec = json.load(handle)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    for obj in spec["objects"]:
        add_object(obj)
    for index, light in enumerate(spec["lights"]):
        add_light(index, light)
    add_camera(spec["camera"])
    set_world(spec["world"])
    configure(scene, spec["render"], args[1])


main()
