using System;
using System.Collections.Generic;
using System.IO;
using Nuxiva.Runtime;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.SceneManagement;
#if NUXIVA_DOTS
using Unity.Scenes;
#endif

namespace Nuxiva.Bridge
{
    [Serializable]
    public sealed class JobObject
    {
        public string name;
        public string shape;
        public float[] position;
        public float[] up;
        public float[] forward;
        public float[] scale;
        public float[] color;
        public float metallic;
        public float roughness;
        public float emission;
        public float[] velocity;
        public float spin;
    }

    [Serializable]
    public sealed class JobLight
    {
        public string kind;
        public float[] position;
        public float[] direction;
        public float[] color;
        public float intensity;
        public float range;
    }

    [Serializable]
    public sealed class JobCamera
    {
        public float[] position;
        public float[] target;
        public float fov;
    }

    [Serializable]
    public sealed class JobWorld
    {
        public float[] color;
        public float strength;
    }

    [Serializable]
    public sealed class Job
    {
        public int version;
        public string op;
        public string path;
        public bool dots;
        public string target;
        public string output;
        public JobObject[] objects;
        public JobLight[] lights;
        public JobCamera camera;
        public JobWorld world;
    }

    [Serializable]
    public sealed class Result
    {
        public bool ok;
        public string error;
        public string path;
        public int count;
        public List<string> items = new List<string>();
    }

    public static class EditorEntry
    {
        const long MaxJobBytes = 8L * 1024 * 1024;
        const int MaxItems = 4000;

        public static void Run()
        {
            var result = new Result();
            string root = Path.GetFullPath(Path.Combine(Application.dataPath, ".."));
            string work = Path.Combine(root, ".nuxiva");
            try
            {
                string jobPath = Path.GetFullPath(Environment.GetEnvironmentVariable("NUXIVA_JOB") ?? string.Empty);
                if (!string.Equals(Path.GetDirectoryName(jobPath), work, StringComparison.Ordinal))
                    throw new InvalidOperationException("job.path");
                var info = new FileInfo(jobPath);
                if (!info.Exists || info.Length > MaxJobBytes || (info.Attributes & FileAttributes.ReparsePoint) != 0)
                    throw new InvalidOperationException("job.file");
                var job = JsonUtility.FromJson<Job>(File.ReadAllText(jobPath));
                if (job == null || job.version != 1)
                    throw new InvalidOperationException("job.version");
                switch (job.op)
                {
                    case "build_scene": BuildScene(job, result); break;
                    case "inspect": Inspect(job, result); break;
                    case "import": Import(job, result); break;
                    case "build": BuildPlayer(job, root, result); break;
                    default: throw new InvalidOperationException("job.op");
                }
            }
            catch (Exception e)
            {
                result.ok = false;
                result.error = e.GetType().Name + ": " + e.Message;
            }
            Directory.CreateDirectory(work);
            File.WriteAllText(Path.Combine(work, "result.json"), JsonUtility.ToJson(result));
            EditorApplication.Exit(result.ok ? 0 : 3);
        }

        static string AssetPath(string path, string ext)
        {
            if (string.IsNullOrEmpty(path) || !path.StartsWith("Assets/", StringComparison.Ordinal) || path.Contains("..") || path.Contains("\\") || !path.EndsWith(ext, StringComparison.Ordinal))
                throw new InvalidOperationException("asset.path");
            return path;
        }

        static Vector3 V(float[] v)
        {
            if (v == null || v.Length != 3) throw new InvalidOperationException("vector");
            return new Vector3(v[0], v[1], v[2]);
        }

        static Color C(float[] v, float gain = 1f)
        {
            if (v == null || v.Length != 3) throw new InvalidOperationException("color");
            return new Color(v[0] * gain, v[1] * gain, v[2] * gain, 1f);
        }

        static Shader DefaultShader()
        {
            var pipeline = GraphicsSettings.defaultRenderPipeline;
            if (pipeline != null && pipeline.defaultMaterial != null) return pipeline.defaultMaterial.shader;
            return Shader.Find("Standard");
        }

        static Material MakeMaterial(JobObject o, string folder, Shader shader)
        {
            var material = new Material(shader);
            var color = C(o.color);
            if (material.HasProperty("_BaseColor")) material.SetColor("_BaseColor", color);
            if (material.HasProperty("_Color")) material.SetColor("_Color", color);
            if (material.HasProperty("_Metallic")) material.SetFloat("_Metallic", o.metallic);
            if (material.HasProperty("_Smoothness")) material.SetFloat("_Smoothness", 1f - o.roughness);
            if (material.HasProperty("_Glossiness")) material.SetFloat("_Glossiness", 1f - o.roughness);
            if (o.emission > 0f && material.HasProperty("_EmissionColor"))
            {
                material.EnableKeyword("_EMISSION");
                material.SetColor("_EmissionColor", C(o.color, o.emission));
            }
            string path = AssetDatabase.GenerateUniqueAssetPath(folder + "/" + o.name + ".mat");
            AssetDatabase.CreateAsset(material, path);
            return material;
        }

        static PrimitiveType Primitive(string shape)
        {
            switch (shape)
            {
                case "cube": return PrimitiveType.Cube;
                case "sphere": return PrimitiveType.Sphere;
                case "cylinder": return PrimitiveType.Cylinder;
                case "plane": return PrimitiveType.Plane;
                default: throw new InvalidOperationException("shape");
            }
        }

        static void Spawn(JobObject o, string folder, Shader shader, Scene scene)
        {
            var go = GameObject.CreatePrimitive(Primitive(o.shape));
            go.name = o.name;
            go.transform.SetPositionAndRotation(V(o.position), Quaternion.LookRotation(V(o.forward), V(o.up)));
            go.transform.localScale = V(o.scale);
            go.GetComponent<MeshRenderer>().sharedMaterial = MakeMaterial(o, folder, shader);
            var velocity = V(o.velocity);
            if (velocity.sqrMagnitude > 0f || Mathf.Abs(o.spin) > 0f)
            {
                var motion = go.AddComponent<NuxivaMotion>();
                motion.velocity = velocity;
                motion.spinDegreesPerSecond = o.spin;
            }
            SceneManager.MoveGameObjectToScene(go, scene);
        }

        static void AddLight(JobLight l, int index)
        {
            var go = new GameObject("Light_" + index);
            var light = go.AddComponent<Light>();
            switch (l.kind)
            {
                case "directional": light.type = LightType.Directional; break;
                case "spot": light.type = LightType.Spot; light.spotAngle = 45f; break;
                default: light.type = LightType.Point; break;
            }
            go.transform.position = V(l.position);
            var direction = V(l.direction);
            if (direction.sqrMagnitude > 0f) go.transform.rotation = Quaternion.LookRotation(direction);
            light.color = C(l.color);
            light.intensity = l.intensity;
            light.range = l.range;
            light.shadows = LightShadows.Soft;
        }

        static void BuildScene(Job job, Result result)
        {
            string path = AssetPath(job.path, ".unity");
            string folder = path.Substring(0, path.Length - ".unity".Length) + "_Materials";
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            Directory.CreateDirectory(folder);
            AssetDatabase.Refresh();
            var main = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            RenderSettings.ambientMode = AmbientMode.Flat;
            RenderSettings.ambientLight = C(job.world.color, job.world.strength);
            var camGo = new GameObject("Camera");
            camGo.tag = "MainCamera";
            var cam = camGo.AddComponent<Camera>();
            camGo.transform.position = V(job.camera.position);
            camGo.transform.LookAt(V(job.camera.target), Vector3.up);
            cam.fieldOfView = job.camera.fov;
            cam.clearFlags = CameraClearFlags.SolidColor;
            cam.backgroundColor = C(job.world.color);
            for (int i = 0; i < job.lights.Length; i++) AddLight(job.lights[i], i);
            var shader = DefaultShader();
            var content = main;
            string entitiesPath = null;
            if (job.dots)
            {
#if NUXIVA_DOTS
                entitiesPath = path.Substring(0, path.Length - ".unity".Length) + "_Entities.unity";
                content = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Additive);
#else
                throw new InvalidOperationException("dots.entities_package_missing");
#endif
            }
            foreach (var o in job.objects) Spawn(o, folder, shader, content);
#if NUXIVA_DOTS
            if (entitiesPath != null)
            {
                EditorSceneManager.SaveScene(content, entitiesPath);
                EditorSceneManager.CloseScene(content, true);
                var holder = new GameObject("Entities");
                SceneManager.MoveGameObjectToScene(holder, main);
                var sub = holder.AddComponent<SubScene>();
                sub.SceneAsset = AssetDatabase.LoadAssetAtPath<SceneAsset>(entitiesPath);
                result.items.Add(entitiesPath);
            }
#endif
            if (!EditorSceneManager.SaveScene(main, path)) throw new InvalidOperationException("scene.save");
            AssetDatabase.SaveAssets();
            result.ok = true;
            result.path = path;
            result.count = job.objects.Length;
        }

        static void Walk(Transform t, string prefix, Result result)
        {
            if (result.items.Count >= MaxItems) return;
            string path = prefix + t.name;
            var names = new List<string>();
            foreach (var c in t.GetComponents<Component>()) if (c != null) names.Add(c.GetType().Name);
            result.items.Add(path + "|" + string.Join(",", names));
            for (int i = 0; i < t.childCount; i++) Walk(t.GetChild(i), path + "/", result);
        }

        static void Inspect(Job job, Result result)
        {
            var scene = EditorSceneManager.OpenScene(AssetPath(job.path, ".unity"), OpenSceneMode.Single);
            foreach (var go in scene.GetRootGameObjects()) Walk(go.transform, string.Empty, result);
            result.ok = true;
            result.path = job.path;
            result.count = result.items.Count;
        }

        static void Import(Job job, Result result)
        {
            string path = job.target ?? string.Empty;
            if (!path.StartsWith("Assets/", StringComparison.Ordinal) || path.Contains("..")) throw new InvalidOperationException("asset.path");
            AssetDatabase.ImportAsset(path, ImportAssetOptions.ForceSynchronousImport);
            result.ok = AssetDatabase.LoadMainAssetAtPath(path) != null;
            result.path = path;
        }

        static BuildTarget Target(string name)
        {
            switch (name)
            {
                case "windows64": return BuildTarget.StandaloneWindows64;
                case "linux64": return BuildTarget.StandaloneLinux64;
                case "macos": return BuildTarget.StandaloneOSX;
                case "webgl": return BuildTarget.WebGL;
                case "android": return BuildTarget.Android;
                default: throw new InvalidOperationException("build.target");
            }
        }

        static void BuildPlayer(Job job, string root, Result result)
        {
            string output = Path.GetFullPath(Path.Combine(root, job.output ?? string.Empty));
            if (!output.StartsWith(root + Path.DirectorySeparatorChar, StringComparison.Ordinal)) throw new InvalidOperationException("build.output");
            var scenes = new List<string>();
            foreach (var s in EditorBuildSettings.scenes) if (s.enabled) scenes.Add(s.path);
            if (scenes.Count == 0) scenes.Add(AssetPath(job.path, ".unity"));
            var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions
            {
                scenes = scenes.ToArray(),
                locationPathName = output,
                target = Target(job.target),
                options = BuildOptions.None,
            });
            result.ok = report.summary.result == BuildResult.Succeeded;
            result.path = output;
            result.count = (int)report.summary.totalErrors;
        }
    }
}
