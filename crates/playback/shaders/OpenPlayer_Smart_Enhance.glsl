//!PARAM ops_intensity
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
78.0

//!PARAM ops_detail
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
38.0

//!PARAM ops_threshold
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
18.0

//!PARAM ops_radius
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
45.0

//!PARAM ops_texture
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
55.0

//!PARAM ops_edges
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
74.0

//!PARAM ops_dark
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
40.0

//!PARAM ops_saturation
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
32.0

//!PARAM ops_contrast
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
42.0

//!PARAM ops_luminance
//!TYPE DYNAMIC float
//!MINIMUM -50
//!MAXIMUM 50
-4.0

//!PARAM ops_shadows
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
75.0

//!PARAM ops_highlights
//!TYPE DYNAMIC float
//!MINIMUM 0
//!MAXIMUM 100
85.0

//!HOOK MAIN
//!BIND HOOKED
//!DESC OpenPlayer Smart Enhance

// SPDX-License-Identifier: MIT
// Independent OpenPlayer SDR pass. Analyze encoded luma before final scaling.
// Keep the center pixel's chroma direction and alpha. No spatial resynthesis.
float ops_y(vec2 step_px) {
    return dot(HOOKED_tex(HOOKED_pos + step_px * HOOKED_pt).rgb,
               vec3(0.2126, 0.7152, 0.0722));
}

vec4 hook() {
    vec4 src = HOOKED_tex(HOOKED_pos);
    float y = dot(src.rgb, vec3(0.2126, 0.7152, 0.0722));
    // Fixed axial differences steer four bilinear diagonal samples. At a
    // strong boundary the diagonals move closer to the center to avoid halos.
    vec4 crossY = vec4(ops_y(vec2(-1,0)), ops_y(vec2(1,0)),
                       ops_y(vec2(0,-1)), ops_y(vec2(0,1)));
    float grad = length(crossY.xz - crossY.yw);
    float edge = smoothstep(0.045, 0.38, grad) * (ops_edges * 0.01);
    float r = mix(0.65 + ops_radius * 0.009, 0.52, edge);
    vec4 diagY = vec4(ops_y(vec2(r,r)), ops_y(vec2(-r,r)),
                      ops_y(vec2(r,-r)), ops_y(vec2(-r,-r)));
    float mean = (y + dot(crossY + diagY, vec4(1.0))) / 9.0;
    float variance = max(0.0, (y*y + dot(crossY,crossY) + dot(diagY,diagY))/9.0 - mean*mean);
    float textureGate = mix(1.0, smoothstep(0.00005,0.003,variance), ops_texture * 0.01);
    float darkGain = 1.0 + ops_dark * 0.009 * (1.0 - smoothstep(0.12,0.48,mean));
    // Rotationally balanced nine-point Laplacian with a soft dead zone.
    float lap = y - dot(4.0 * crossY + diagY, vec4(0.05));
    float magnitude = max(abs(lap) - ops_threshold / 1530.0, 0.0);
    float gain = ops_detail * 0.016 * textureGate * darkGain * (1.0 - 0.82 * edge);
    float detail = sign(lap) * gain * (0.055 * magnitude / (0.055 + magnitude));

    // Endpoint-preserving cubic S-curve and signed midtone lift.
    float mid = 4.0 * y * (1.0 - y);
    float tone = mid * (ops_contrast * 0.0048 * (y - 0.5) + ops_luminance * 0.002);
    vec3 chroma = src.rgb - vec3(y);
    float hi = max(max(chroma.r, chroma.g), chroma.b);
    float lo = min(min(chroma.r, chroma.g), chroma.b);
    float quiet = 1.0 - smoothstep(0.20, 0.90, hi - lo);
    float boost = 1.0 + ops_saturation * 0.006 * quiet * (0.45 + 0.55 * mid);
    // Limit the requested shift before adding saturation. Clamping the
    // full chroma vector here would wash out already vivid SDR colors.
    float deltaY = clamp(tone + detail, min(0.0, -y-lo), max(0.0, 1.0-y-hi));
    float room = min((1.0-y-deltaY)/max(hi,0.00001), (y+deltaY)/max(-lo,0.00001));
    vec3 adjusted = src.rgb + vec3(deltaY) + chroma * (clamp(room, 1.0, boost) - 1.0);
    float shadow = 1.0 - ops_shadows * 0.01 * (1.0 - smoothstep(0.015,0.23,y));
    float bright = 1.0 - ops_highlights * 0.01 * smoothstep(0.74,0.985,y);
    float blend = ops_intensity * 0.01 * shadow * bright;
    return vec4(mix(src.rgb, adjusted, blend), src.a);
}
