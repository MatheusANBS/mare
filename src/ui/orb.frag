#version 330 core
// Orbe de vidro com líquido. p = 1 é a borda do vidro; o quadro vai até EXTENT.

in vec2 v_pos;
out vec4 frag;

uniform float u_time;
uniform float u_level;     // 0..1
uniform vec3  u_color;
uniform float u_tilt;      // inclinação da superfície
uniform float u_churn;     // agitação durante a limpeza, 0..1
uniform float u_ring;      // onda de choque, 0..1 (1 = apagada)
uniform float u_detail;    // 1 no orbe grande, 0 no pequeno
uniform vec2  u_look;      // reflexo acompanha o cursor
uniform float u_alpha;
uniform float u_pixel;     // tamanho de um pixel em unidades do orbe

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
               mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

float fbm(vec2 p) {
    float sum = 0.0, amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * noise(p);
        p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.3;
        amp *= 0.5;
    }
    return sum;
}

float wave(float x, float phase) {
    float amp = mix(0.018, 0.075, u_churn);
    float t = u_time * mix(1.0, 2.6, u_churn);
    return amp * (sin(x * 3.1 + t * 1.5 + phase) + 0.55 * sin(x * 5.7 - t * 2.1 + phase * 2.3));
}

vec3 liquid(vec2 p, float depth, float bulge) {
    // Redemoinho que se forma durante a limpeza.
    float r = length(p);
    float angle = u_churn * 2.6 * exp(-r * 1.4) * sin(u_time * 0.9) + u_churn * u_time * 0.5;
    vec2 q = mat2(cos(angle), -sin(angle), sin(angle), cos(angle)) * p;
    q *= 1.55 - 0.35 * bulge;

    float t = u_time * 0.16;
    vec2 warp = vec2(fbm(q + vec2(0.0, t)), fbm(q + vec2(5.2, -t * 1.2)));
    float body = fbm(q * 1.2 + warp * 2.4 + vec2(t * 0.6, -t));
    float veins = pow(1.0 - abs(2.0 * fbm(q * 1.5 + warp * 1.7 - t) - 1.0), 6.0);

    vec3 deep = u_color * u_color * 0.20 + vec3(0.004, 0.016, 0.020);
    vec3 light = mix(u_color, vec3(1.0), 0.30);
    vec3 color = mix(deep, u_color * 0.86, smoothstep(0.22, 0.78, body));
    color += light * veins * 0.26;
    color *= mix(1.10, 0.42, smoothstep(0.0, 1.5, depth));
    color += u_color * 0.34 * exp(-depth * 7.0);
    return color;
}

float bubbles(vec2 p, float surface) {
    float sum = 0.0;
    for (int i = 0; i < 12; i++) {
        float seed = float(i) + 1.0;
        float h = hash(vec2(seed, 3.7));
        float speed = mix(0.07, 0.15, h) * mix(1.0, 3.0, u_churn);
        float life = fract(u_time * speed + h * 7.0);
        float x = (hash(vec2(seed, 9.1)) - 0.5) * 1.3 + 0.05 * sin(u_time * 1.3 + seed * 2.0);
        vec2 at = vec2(x, mix(-0.95, surface, life));
        float size = mix(0.012, 0.034, hash(vec2(seed, 1.3)));
        float d = length(p - at);
        float rim = smoothstep(size, size * 0.75, d) - 0.75 * smoothstep(size * 0.8, size * 0.45, d);
        sum += rim * smoothstep(0.0, 0.12, life) * smoothstep(1.0, 0.9, life);
    }
    return sum;
}

void main() {
    vec2 p = v_pos;
    float r = length(p);
    float edge = max(u_pixel * 1.5, 0.002);
    float inside = 1.0 - smoothstep(1.0 - edge, 1.0, r);

    vec3 color = vec3(0.0);
    float coverage = 0.0;

    if (r < 1.0) {
        float z = sqrt(1.0 - r * r);
        float fresnel = pow(1.0 - z, 2.6);

        // A superfície é um disco visto um pouco de cima: borda de trás e da frente.
        float h = mix(-0.90, 0.90, u_level);
        float half_width = sqrt(max(1.0 - h * h, 0.0001));
        float bow = 0.085 * sqrt(max(1.0 - pow(p.x / half_width, 2.0), 0.0));
        float slope = u_tilt * p.x;
        float front = h + slope - bow + wave(p.x, 0.0);
        float back  = h + slope + bow + wave(p.x, 2.1) * 0.7;
        float aa = max(u_pixel * 1.2, 0.003);
        float in_front = smoothstep(front + aa, front - aa, p.y);
        float in_top = smoothstep(max(back, front) + aa, max(back, front) - aa, p.y);

        // Vidro vazio.
        vec3 glass = vec3(0.050, 0.070, 0.073) + u_color * 0.045 * (1.0 - z);
        glass += u_color * 0.09 * exp(-max(p.y - h, 0.0) * 3.2);

        // Topo do líquido.
        float shimmer = noise(vec2(p.x * 6.0, (p.y - h) * 30.0) + u_time * 0.8);
        vec3 top = mix(u_color * 0.62, mix(u_color, vec3(1.0), 0.32), 0.25 + 0.6 * shimmer);

        vec3 body = liquid(p, max(front - p.y, 0.0), z);
        body += mix(u_color, vec3(1.0), 0.6) * bubbles(p, front) * 0.5 * u_detail;
        // Linha de luz no contato da frente.
        body += vec3(0.9, 1.0, 0.97) * 0.38 * exp(-pow((p.y - front) / 0.012, 2.0));

        color = mix(glass, top, in_top);
        color = mix(color, body, in_front);
        // Penumbra atrás do número, para ele se ler sobre qualquer nível.
        color *= 1.0 - 0.42 * u_detail * exp(-pow(p.x / 0.52, 2.0) - pow(p.y / 0.32, 2.0));

        // Volume, borda e reflexos do vidro.
        color *= mix(0.62, 1.0, smoothstep(0.0, 0.55, z));
        color += mix(u_color, vec3(0.8, 1.0, 0.97), 0.35) * fresnel * 0.42;
        vec2 shine = p - vec2(-0.40, 0.58) - u_look * 0.10;
        shine = mat2(0.82, -0.57, 0.57, 0.82) * shine;
        float gloss = exp(-pow(shine.x / 0.26, 2.0) - pow(shine.y / 0.075, 2.0));
        color += vec3(0.92, 1.0, 0.98) * gloss * 0.36;
        vec2 low = p - vec2(0.42, -0.66) + u_look * 0.06;
        color += u_color * exp(-dot(low, low) * 16.0) * 0.20;

        coverage = inside;
        color *= inside;
    }

    // Luz que vaza para o fundo (aditiva: some sem escurecer).
    float outside = max(r - 1.0, 0.0);
    float glow = exp(-outside * 5.5) * (0.13 + 0.17 * u_churn) * (1.0 - inside);
    glow *= smoothstep(1.62, 1.15, r);
    color += u_color * glow;

    // Onda de choque ao terminar.
    float fade = 1.0 - u_ring;
    float at = 1.0 + 0.55 * (1.0 - pow(fade, 3.0));
    color += u_color * exp(-pow((r - at) / 0.018, 2.0)) * fade * fade * 0.85 * (1.0 - inside);

    // Gotas liberadas durante a limpeza.
    if (u_churn > 0.01 && u_detail > 0.5) {
        for (int i = 0; i < 22; i++) {
            float seed = float(i) * 1.7 + 0.5;
            float h1 = hash(vec2(seed, 2.2)), h2 = hash(vec2(seed, 8.4));
            float life = fract(u_time * mix(0.35, 0.75, h1) + h2);
            float a = 6.2832 * h2 + u_time * 0.25 + life * 0.7;
            vec2 drop = vec2(cos(a), sin(a)) * (0.99 + 0.55 * life);
            float size = mix(0.020, 0.008, life) * mix(0.6, 1.2, h1);
            float mask = smoothstep(size + edge, size - edge, length(p - drop));
            color += mix(u_color, vec3(1.0), 0.25) * mask * (1.0 - life) * u_churn * (1.0 - inside);
        }
    }

    // Quebra as faixas dos degradês escuros.
    color += (hash(gl_FragCoord.xy + fract(u_time)) - 0.5) / 255.0 * step(0.002, coverage + glow);
    frag = vec4(max(color, 0.0), coverage) * u_alpha;
}
