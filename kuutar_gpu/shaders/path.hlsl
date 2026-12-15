// Aggregate chronologically within one realized branch. Publishing each
// weighted subtotal to a separate buffer prevents contraction of a
// probability multiplication with a later cross-path addition.
struct Hit { double normal, critical, expected; uint role, reserved; };
struct Path { uint start, count; double weight, duration; };
struct Weighted {
    double contributions[4], critical[4], normal[4];
    double duration, mass;
};
StructuredBuffer<Hit> hits : register(t0);
StructuredBuffer<Path> paths : register(t1);
RWStructuredBuffer<Weighted> subtotals : register(u0);

[numthreads(64, 1, 1)]
void main(uint lane : SV_DispatchThreadID) {
    uint count, stride;
    paths.GetDimensions(count, stride);
    if (lane >= count) return;
    Path path = paths[lane];
    precise Weighted subtotal = (Weighted)0;
    precise double expected[4], normal[4], critical[4];
    [unroll] for (uint k = 0; k < 4; ++k) {
        expected[k] = 0;
        normal[k] = 0;
        critical[k] = 0;
    }
    [loop] for (uint i = path.start; i < path.start + path.count; ++i) {
        Hit hit = hits[i];
        expected[hit.role] += hit.expected;
        critical[hit.role] += hit.critical;
        normal[hit.role] += hit.normal;
    }
    [unroll] for (uint role = 0; role < 4; ++role) {
        subtotal.contributions[role] = expected[role] * path.weight;
        subtotal.critical[role] = critical[role] * path.weight;
        subtotal.normal[role] = normal[role] * path.weight;
    }
    subtotal.mass = path.weight;
    subtotal.duration = path.weight * path.duration;
    subtotals[lane] = subtotal;
}
