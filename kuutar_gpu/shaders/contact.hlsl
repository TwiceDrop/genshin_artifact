// A lane resolves one target of a hit. For automatic reactions, all members
// and every correlated catalogue outcome stay together in that same lane.
struct Term {
    double a, b, c, d, e, f, g, h;
    double rate, critDamage, elevation, resistance, weight;
    uint role, special;
};
struct Hit { double normal, critical, expected; uint role, reserved; };
StructuredBuffer<Term> terms : register(t0);
StructuredBuffer<uint4> events : register(t1);
RWStructuredBuffer<Hit> hits : register(u0);

double resistance(double x) {
    if (x < 0) return 1 - x * 0.5;
    if (x < 0.75) return 1 - x;
    return 1 / (1 + 4 * x);
}

precise double amount(Term m) {
    if (m.special == 0) {
        // scaling, independent multiplier, additions, bonus, amplification,
        // defense, resistance, final multiplier
        return (m.a * m.b + m.c) * (1 + m.d) * m.e * m.f * m.g * m.h;
    }
    // Base and addend precede mastery; the support flat follows it.
    double baseValue = m.a * m.b + m.c;
    double bonus = m.f + 6 * m.d / (2000 + m.d);
    double body = baseValue * (1 + m.e) * (1 + bonus) * m.g;
    return (body + m.h) * (1 + m.elevation) * resistance(m.resistance);
}

double rate(Term m) { return min(max(m.rate, 0), 1); }

// Construct binary64 constants from bits to avoid a transitory binary32
// literal. Shares are 60%, 30%, 5% and 5%.
double share(uint position) {
    if (position == 0) return asdouble(0x33333333, 0x3fe33333);
    if (position == 1) return asdouble(0x33333333, 0x3fd33333);
    return asdouble(0x9999999a, 0x3fa99999);
}

[numthreads(64, 1, 1)]
void main(uint lane : SV_DispatchThreadID) {
    uint count, stride;
    events.GetDimensions(count, stride);
    if (lane >= count) return;
    uint4 event = events[lane];
    uint first = event.x, n = event.y, shots = event.z, destination = event.w;
    if (shots == 0) {
        Term m = terms[first];
        precise double v = amount(m);
        Hit hit = {v, v * (1 + m.critDamage), v * (1 + rate(m) * m.critDamage), m.role, 0};
        hits[destination] = hit;
        return;
    }
    precise double normal[4], critical[4], expected[4];
    precise double baseValue[4], crit[4], probability[4], values[4];
    uint i;
    [unroll] for (i = 0; i < 4; ++i) {
        normal[i] = 0;
        critical[i] = 0;
        expected[i] = 0;
    }
    [loop] for (uint shot = 0; shot < shots; ++shot) {
        uint row = first + shot * n;
        double weight = terms[row].weight;
        [loop] for (i = 0; i < n; ++i) {
            Term m = terms[row + i];
            baseValue[i] = amount(m);
            crit[i] = baseValue[i] * (1 + m.critDamage);
            probability[i] = rate(m);
        }
        uint outcomes = 1u << n;
        [loop] for (uint mask = 0; mask < outcomes; ++mask) {
            precise double mass = 1;
            [loop] for (i = 0; i < n; ++i) {
                bool chosen = (mask & (1u << i)) != 0;
                mass *= chosen ? probability[i] : 1 - probability[i];
                values[i] = chosen ? crit[i] : baseValue[i];
            }
            [loop] for (i = 0; i < n; ++i) {
                uint position = 0;
                [loop] for (uint j = 0; j < n; ++j) {
                    // Inputs are in stable actor order, including exact ties.
                    if (values[j] > values[i] || (values[j] == values[i] && j < i)) ++position;
                }
                precise double v = values[i] * share(position) * weight;
                if (mask == 0) normal[i] += v;
                if (mask == outcomes - 1) critical[i] += v;
                expected[i] += v * mass;
            }
        }
    }
    [loop] for (i = 0; i < n; ++i) {
        Hit hit = {normal[i], critical[i], expected[i], terms[first + i].role, 0};
        hits[destination + i] = hit;
    }
}
