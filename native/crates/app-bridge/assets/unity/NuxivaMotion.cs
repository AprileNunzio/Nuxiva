using UnityEngine;
#if NUXIVA_DOTS
using Unity.Burst;
using Unity.Entities;
using Unity.Mathematics;
using Unity.Transforms;
#endif

namespace Nuxiva.Runtime
{
    public sealed class NuxivaMotion : MonoBehaviour
    {
        public Vector3 velocity;
        public float spinDegreesPerSecond;

        void Update()
        {
            transform.position += velocity * Time.deltaTime;
            transform.Rotate(0f, spinDegreesPerSecond * Time.deltaTime, 0f, Space.World);
        }
    }

#if NUXIVA_DOTS
    public struct Motion : IComponentData
    {
        public float3 Velocity;
        public float SpinRadiansPerSecond;
    }

    public sealed class NuxivaMotionBaker : Baker<NuxivaMotion>
    {
        public override void Bake(NuxivaMotion authoring)
        {
            var entity = GetEntity(TransformUsageFlags.Dynamic);
            AddComponent(entity, new Motion
            {
                Velocity = authoring.velocity,
                SpinRadiansPerSecond = math.radians(authoring.spinDegreesPerSecond),
            });
        }
    }

    [BurstCompile]
    public partial struct MotionJob : IJobEntity
    {
        public float DeltaTime;

        void Execute(ref LocalTransform transform, in Motion motion)
        {
            transform.Position += motion.Velocity * DeltaTime;
            transform = transform.RotateY(motion.SpinRadiansPerSecond * DeltaTime);
        }
    }

    [BurstCompile]
    public partial struct MotionSystem : ISystem
    {
        [BurstCompile]
        public void OnUpdate(ref SystemState state)
        {
            new MotionJob { DeltaTime = SystemAPI.Time.DeltaTime }.ScheduleParallel();
        }
    }
#endif
}
