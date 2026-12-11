extends SceneTree

const LIMIT := 4000

func _init() -> void:
	var args := OS.get_cmdline_user_args()
	var report := {"ok": false}
	if args.size() == 1 and _safe(args[0]):
		var packed := ResourceLoader.load(args[0], "PackedScene", ResourceLoader.CACHE_MODE_IGNORE) as PackedScene
		if packed != null:
			var root := packed.instantiate()
			var nodes: Array = []
			_walk(root, root, nodes)
			report = {"ok": true, "root": root.get_class(), "count": nodes.size(), "nodes": nodes}
			root.free()
	print("NUXIVA_RESULT " + JSON.stringify(report))
	quit(0 if report["ok"] else 3)

func _safe(path: String) -> bool:
	return path.begins_with("res://") and path.ends_with(".tscn") and not path.contains("..") and not path.contains("\\")

func _vec(v: Vector3) -> Array:
	return [snappedf(v.x, 0.0001), snappedf(v.y, 0.0001), snappedf(v.z, 0.0001)]

func _walk(root: Node, node: Node, out: Array) -> void:
	if out.size() >= LIMIT:
		return
	var item := {"path": str(root.get_path_to(node)), "type": node.get_class()}
	if node is Node3D:
		var t: Transform3D = node.transform
		item["origin"] = _vec(t.origin)
		item["basis_columns"] = [_vec(t.basis.x), _vec(t.basis.y), _vec(t.basis.z)]
	if node is AnimationPlayer:
		item["animations"] = Array(node.get_animation_list())
	if node is MeshInstance3D and node.mesh != null:
		item["mesh"] = node.mesh.get_class()
	out.append(item)
	for child in node.get_children():
		_walk(root, child, out)
