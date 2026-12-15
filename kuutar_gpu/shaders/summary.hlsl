// Combine paths in probability order and divide once by mean duration.
struct Weighted {
    double contributions[4], critical[4], normal[4];
    double duration, mass;
};
struct Summary {
    double contributions[4], critical[4], normal[4];
    double damage, dps, duration, mass;
};
StructuredBuffer<Weighted> paths : register(t0);
StructuredBuffer<uint2> candidates : register(t1);
RWStructuredBuffer<Summary> results : register(u0);

[numthreads(64, 1, 1)]
void main(uint lane : SV_DispatchThreadID) {
    uint count, stride;
    candidates.GetDimensions(count, stride);
    if (lane >= count) return;
    uint2 c = candidates[lane];
    precise Summary result = (Summary)0;
    [loop] for (uint index = c.x; index < c.x + c.y; ++index) {
        Weighted path = paths[index];
        [unroll] for (uint role = 0; role < 4; ++role) {
            result.contributions[role] += path.contributions[role];
            result.critical[role] += path.critical[role];
            result.normal[role] += path.normal[role];
        }
        result.mass += path.mass;
        result.duration += path.duration;
    }
    [unroll] for (uint k = 0; k < 4; ++k) result.damage += result.contributions[k];
    result.dps = result.damage / result.duration;
    results[lane] = result;
}
