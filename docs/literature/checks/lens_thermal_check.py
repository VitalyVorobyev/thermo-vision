"""Numeric checks for the thermal derivative of fx and of defocus (pure Python).

Sign convention (as in etendue-optics): e = z_E - z_H, positive toward the object.
Lengths in mm. c = fx * pitch.
"""
import math

def mp(f, e): return f / (f - e)
def c_div(f, v0, e): return (v0 + f * e / (f - e)) / mp(f, e)   # slopes divided by m_p
def c_mul(f, v0, e): return (v0 + f * e / (f - e)) * mp(f, e)   # formula as written in the brief
def c_closed(f, v0, e): return v0 * (1 - e / f) + e
def v_img(f, u): return f * u / (u - f)

def dc_analytic(f, v0, e, df, dv0, de):
    m = v0 / f - 1
    return (1 - e / f) * dv0 - m * de + v0 * e / f**2 * df

def fd(g, h=1e-3): return (g(h) - g(-h)) / (2 * h)

print("== 1. ray trace of a two-group lens with an inner stop against the formulas")
# z grows toward the sensor. group a at 0, stop at s, group b at t, sensor at t + b
def trace(y, w, fa, fb, t, b):               # ray height y, slope w at group a
    w = w - y / fa; y = y + w * t
    w = w - y / fb; return y + w * b
def system(fa, fb, s, t, b):
    # reduced system
    phi = 1/fa + 1/fb - t/(fa*fb); f = 1/phi
    bfd = f * (1 - t/fa); ffd = f * (1 - t/fb)
    zH2 = t + bfd - f                        # rear principal point
    zH1 = -ffd + f                           # front principal point
    # entrance pupil: image of stop through group a (stop at distance s behind a)
    zE = 1 / (1/s - 1/fa)                    # position behind a (toward sensor) as seen from object space
    e = -(zE - zH1)                          # positive toward the object
    return f, zH1, zH2, zE, e, t + b - zH2   # last: v0
def c_trace(fa, fb, s, t, b):
    *_, = ()
    f, zH1, zH2, zE, e, v0 = system(fa, fb, s, t, b)
    w = 1e-3                                 # chief ray aimed at E: height at group a
    return abs(trace(-zE * w, w, fa, fb, t, b) / w)
for name, L in {"retrofocus": (-40.0, 18.0, 14.0, 22.0), "telephoto": (30.0, -60.0, 6.0, 12.0),
                "front stop-ish": (50.0, 40.0, 1.0, 10.0)}.items():
    fa, fb, s, t = L
    f, *_ = system(fa, fb, s, t, 1.0)
    bfd = f * (1 - t/fa); b = bfd + f * 0.05 # focused at magnification 0.05
    f, zH1, zH2, zE, e, v0 = system(fa, fb, s, t, b)
    ct = c_trace(fa, fb, s, t, b)
    print(f"{name:15s} f={f:.4f} e={e:.4f} m_p={mp(f,e):.4f} v0={v0:.4f} | traced c={ct:.6f} "
          f"divide={c_div(f,v0,e):.6f} closed={c_closed(f,v0,e):.6f} multiply={c_mul(f,v0,e):.6f}")
    # thermal perturbation of the real system: group focal lengths, barrel, mount
    ba, bb, al, am = 6e-6, 1.5e-6, 23.6e-6, 23.6e-6
    st = lambda T: (fa*(1+ba*T), fb*(1+bb*T), s*(1+al*T), t*(1+al*T), b*(1+am*T))
    d = lambda i: fd(lambda T: system(*st(T))[i])
    df, de, dv0 = d(0), d(4), d(5)
    print(f"    dc/dT traced {fd(lambda T: c_trace(*st(T))):.6e}  analytic {dc_analytic(f,v0,e,df,dv0,de):.6e} mm/K"
          f"  (df {df/f*1e6:.2f} ppm/K, dv0 {dv0/v0*1e6:.2f} ppm/K, de {de*1e3:.4f} um/K)")
    a = 23.6e-6
    su = lambda T: tuple(x*(1+a*T) for x in (fa, fb, s, t, b))
    print(f"    uniform expansion: d ln(c/pitch)/dT = {(fd(lambda T: c_trace(*su(T))/(1+a*T))/ct):.2e} /K")

print("== 2. partial derivatives by finite differences")
f, v0, u, N, p = 25.0, None, 500.0, 2.8, 0.00345
v0 = v_img(f, u); m = v0/f - 1
for M in (0.5, 1.0, 2.7):
    e = f * (1 - 1/M)
    for lab, g, an in (("f ", lambda h: c_div(f+h, v0, e), v0*e/f**2), ("v0", lambda h: c_div(f, v0+h, e), 1-e/f),
                       ("e ", lambda h: c_div(f, v0, e+h), -m)):
        print(f"m_p={M} dc/d{lab}: fd {fd(g):+.9f} analytic {an:+.9f}")
print("   dv_i/df fd %.9f analytic (1+m)^2 %.9f; dv_i/du fd %.9f analytic -m^2 %.9f" %
      (fd(lambda h: v_img(f+h,u)), (1+m)**2, fd(lambda h: v_img(f,u+h)), -m*m))

print("== 3. effect in fx and in focus: f = 25 mm, u = 500 mm, N = 2.8, 10 K")
a_si = 2.555e-6; a_al = 23.6e-6
for M in (1.0, 2.7):
    e = f*(1-1/M); c = c_div(f, v0, e); Nw = N*(1+m/M)
    for lab, bf, dv in (("f only, +5 ppm/K", 5e-6, 0), ("mount only, Al", 0, a_al*v0),
                        ("both", 5e-6, a_al*v0), ("focus-athermal: dv0=(1+m)^2 df", 5e-6, (1+m)**2*5e-6*f)):
        dc = dc_analytic(f, v0, e, bf*f, dv, e*bf)       # m_p held: e scales with f
        dc0 = dc_analytic(f, v0, e, bf*f, dv, 0)         # e held
        dz = dv - (1+m)**2*bf*f
        print(f"m_p={M} {lab:32s} dln fx/dT = {1e6*(dc/c-a_si):+7.2f} (m_p held) {1e6*(dc0/c-a_si):+7.2f} (e held) ppm/K;"
              f" defocus {1e3*dz:+.4f} um/K -> blur diameter at 10 K {abs(dz)*10/Nw*1e3:.3f} um")

print("== 4. TIE-19 equations for N-BK7, e-line, 30 C")
def tie(l=0.5461, T=30.0, n=1.51872, D=(1.86e-6,1.31e-8,-1.37e-11,4.34e-7,6.27e-10,0.170)):
    dT = T-20; D0,D1,D2,E0,E1,lt = D
    ab = (n*n-1)/(2*n)*(D0+2*D1*dT+3*D2*dT**2+(E0+2*E1*dT)/(l*l-lt*lt))
    n15 = 1+1e-8*(6432.8+2949810*l*l/(146*l*l-1)+25540*l*l/(41*l*l-1))
    na = 1+(n15-1)/(1+3.4785e-3*(T-15))
    dna = -0.00367*(na-1)/(1+0.00367*T)
    return ab, dna, (ab-n*dna)/na
ab, dna, rel = tie(); print(f"abs {ab*1e6:.3f}  air {dna*1e6:.3f}  rel {rel*1e6:.3f}  (data sheet +20/+40: abs 1.6, rel 3.0) x1e-6/K")
print(f"thin lens df/f: with n_rel {7.1-rel*1e6/0.51872:.2f}, with n_abs only {7.1-ab*1e6/0.51872:.2f} ppm/K")

print("== 5. separating df and dv0 from scale and defocus: determinant")
for M in (1.0, 2.7):
    det = -(1/M)*(1+m)**2 - (1+m)*(1-1/M); print(M, det, -(1+m)*(1+m/M))
print("== 6. measured slopes, ppm/K")
for lab, s_, f_ in (("Smith&Cope 0.03 mm/30 K, 28.92 mm", 1e-3, 28.92), ("Burmeister WAC B", 1.23e-3, 78.2712),
                  ("Burmeister WAC G", -3.59e-3, 78.2012), ("Burmeister NAC", 0.0107, 549.465)):
    print(f"{lab}: {s_/f_*1e6:.1f}")
print("Robson y drift 1.2 px*2.2 um =", 1.2*2.2, "um; /75 mm lens arm (75-17.526):", 1.2*2.2e-3/(75-17.526)*1e6, "urad")

print("== 7. mean form c = v0/m_p + f(1-1/m_p) and m_p from the lens table of Aggarwal & Ahuja 2001")
for M in (0.7, 1.0, 2.7):
    e = f*(1-1/M); print(M, c_div(f, v0, e), v0/M + f*(1-1/M))
for lab, F, a in (("23FM16",16.28,10.33),("23FM25",25,-6.91),("C31630",16.2,10.29),("C22525",25,5.21),
                  ("DO1614",16,12.07),("DO2514",25,-12.48),("V18x6 at 18",18,17.25),("V18x6 at 70",70,58.6)):
    print(f"{lab}: 1/m_p = {1-a/F:.3f}, m_p = {1/(1-a/F):.2f}")
print("== 8. Jamieson eq. 10 for BK7/SF11 and eq. 16 for a radial gradient")
print((64.17*0.98 + 25.76*10.61)/(64.17-25.76), "ppm/K (paper: 8.51)")
print("n-n_air=0.785, x_g=6.1e-6, dn=11.4e-6, T0=10 mm, 1 K: OPD =", 10e6*(0.785*6.1e-6+11.4e-6), "nm =", 10e6*(0.785*6.1e-6+11.4e-6)/546.1, "waves at 546.1 nm")
print("== 9. pupil-centroid bias: shift = delta * q / (m_p c) for q = 5% of the exit pupil radius")
M=2.7; e=f*(1-1/M); c=c_div(f,v0,e); D=M*f/N; dz=0.0062
print("defocus 6.2 um:", dz*(0.05*D/2)/(M*c)*1e3, "um =", dz*(0.05*D/2)/(M*c)/p, "px")
print("== 10. differential heating of a C-mount front: length 17.526 mm, diameter 25.4 mm, Al")
print("tilt per K top-bottom:", 23.6e-6*17.526/25.4*1e6, "urad/K; K for 46 urad:", 46/(23.6*17.526/25.4))

print("== 11. power from a parabolic radial gradient, edge warmer by 1 K: dphi = -2 t G / a^2")
for lab, t, a_, n, x, dn in (("N-BK7 t=4 a=6", 4, 6, 1.51872, 7.1e-6, 1.6e-6), ("SF11 t=10 a=10", 10, 10, 1.7919, 6.1e-6, 11.3e-6)):
    G = (n-1)*x + dn; dphi = -2*t*G/a_**2
    print(f"{lab}: G = {G*1e6:.2f} ppm/K, dphi = {dphi:.2e} /mm per K, df/f for f = 25 mm: {-dphi*25*1e6:+.0f} ppm per K centre-edge")
