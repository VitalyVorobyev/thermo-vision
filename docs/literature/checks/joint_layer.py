"""A joint with a stiffness per area (N/m^3): closed forms for tests, against a 2-D finite element solution; thin glue layers."""
import numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sla

E1, H1, A1 = 16.9e9, 0.8e-3, 13.5e-6   # half of a board of 1.6 mm, FR-4
E2, H2, A2 = 70e9, 2.0e-3, 24e-6       # aluminium
L, DT = 50e-3, 20.0                    # half length, warming

def shear_lag(kt):
    """slip at the free end, displacement of the board's end, edge shear stress"""
    s1, s2 = E1*H1, E2*H2
    b = np.sqrt(kt*(1/s1 + 1/s2)); slip = (A2 - A1)*DT*np.tanh(b*L)/b
    return slip, (s1*A1 + s2*A2)/(s1 + s2)*DT*L - s2/(s1 + s2)*slip, kt*slip, 1/b

def fem(kt, nx=240, n1=8, n2=14, g=1.02):
    """plane stress, nu = 0, rollers on both mid planes and at x = 0, linear quadrilaterals, interface springs"""
    w = g**-np.arange(nx); x = np.r_[0, np.cumsum(w)]; x *= L/x[-1]
    y1, y2 = np.linspace(0, H1, n1+1), np.linspace(H1, H1+H2, n2+1)
    idx = lambda i, j: i*(n1+n2+2) + j
    nn = (nx+1)*(n1+n2+2); I, J, V = [], [], []; f = np.zeros(2*nn); gp = 1/np.sqrt(3)
    for y, off, E, a in ((y1, 0, E1, A1), (y2, n1+1, E2, A2)):
        D = np.diag([E, E, E/2]); th = D@np.array([a*DT, a*DT, 0])
        for i in range(nx):
            dx = x[i+1]-x[i]
            for j in range(len(y)-1):
                dy = y[j+1]-y[j]; n = [idx(i, off+j), idx(i+1, off+j), idx(i+1, off+j+1), idx(i, off+j+1)]
                K = np.zeros((8, 8)); F = np.zeros(8)
                for r in (-gp, gp):
                    for s in (-gp, gp):
                        nxg = np.array([-(1-s), 1-s, 1+s, -(1+s)])/(2*dx); nyg = np.array([-(1-r), -(1+r), 1+r, 1-r])/(2*dy)
                        B = np.zeros((3, 8)); B[0, ::2] = nxg; B[1, 1::2] = nyg; B[2, ::2] = nyg; B[2, 1::2] = nxg
                        K += B.T@D@B*dx*dy/4; F += B.T@th*dx*dy/4
                d = [k for m in n for k in (2*m, 2*m+1)]
                I += np.repeat(d, 8).tolist(); J += d*8; V += K.ravel().tolist(); np.add.at(f, d, F)
    for i in range(nx):                 # consistent springs, tangential kt and a stiff normal one
        m = (x[i+1]-x[i])/6*np.array([[2, 1], [1, 2]])
        for c, k in ((0, kt), (1, 1e16)):
            a, b = [2*idx(i+p, n1)+c for p in (0, 1)], [2*idx(i+p, n1+1)+c for p in (0, 1)]
            for P, Q, sg in ((a, a, 1), (b, b, 1), (a, b, -1), (b, a, -1)):
                for p in (0, 1):
                    for q in (0, 1): I.append(P[p]); J.append(Q[q]); V.append(sg*k*m[p, q])
    K = sp.csr_matrix((V, (I, J)), shape=(2*nn, 2*nn))
    fix = {2*idx(0, j) for j in range(n1+n2+2)} | {2*idx(i, j)+1 for i in range(nx+1) for j in (0, n1+n2+1)}
    free = np.array([d for d in range(2*nn) if d not in fix]); u = np.zeros(2*nn)
    u[free] = sla.spsolve(K[free][:, free].tocsc(), f[free])
    e1 = u[[2*idx(nx, j) for j in range(n1+1)]]
    return u[2*idx(nx, n1+1)] - e1[-1], np.trapezoid(e1, y1)/H1

print("== plates with a compliant joint: kt, 1/beta mm, slip um, board end um, edge shear MPa | slip with shear of the plates | FEM slip, board end")
for kt in (1e9, 1e10, 1e11, 1e12, 1e13, 1e14):
    s, u, t, lb = shear_lag(kt); ke = 1/(1/kt + H1/(3*E1/2) + H2/(3*E2/2)); se = shear_lag(ke)[0]*ke/kt; fs, fu = fem(kt)
    print(f"{kt:.0e} {lb*1e3:8.3f} {s*1e6:8.4f} {u*1e6:8.3f} {t/1e6:8.3f} | {se*1e6:8.4f} | {fs*1e6:8.4f} {fu*1e6:8.3f}")
print("  limits of the board end um: free", A1*DT*L*1e6, "bonded", (E1*H1*A1+E2*H2*A2)/(E1*H1+E2*H2)*DT*L*1e6)
print("  finer mesh, slip um:", *(f"{kt:.0e} {fem(kt, 480, 16, 28, 1.01)[0]*1e6:.4f}" for kt in (1e10, 1e12, 1e13)))
print("== exact in 3-D: torsion of two bars in line, jump of the twist T/(kt J)")
r, T, kt = 5e-3, 0.1, 1e12; Jp = np.pi*r**4/2; print("  J", Jp, "jump urad", T/(kt*Jp)*1e6, "slip at the rim um", T/(kt*Jp)*r*1e6, "shear MPa", T*r/Jp/1e6)
print("== exact in 3-D: ball in a shell, joint with normal stiffness kn, cooling by 20 K")
def ball(kn, a=5e-3, b=10e-3, Eb=210e9, nb=.3, ab=12e-6, Es=70e9, ns=.33, As=24e-6, dT=-20.):
    cb = (1-2*nb)*a/Eb; cs = a*((1-2*ns)*a**3 + (1+ns)*b**3/2)/(Es*(b**3-a**3))
    return (ab-As)*dT*a/(cb + cs + 1/kn), cb, cs       # pressure; positive in compression
for kn in (1e11, 1e12, 1e13, 1e14, 1e30): print(f"  {kn:.0e} pressure MPa {ball(kn)[0]/1e6:.4f}")
print("== thin layer: apparent modulus / E of a square pad between rigid faces (Tsai, from Eqs. 2, 3 of hesebeck-2015)")
def tsai(a, t, nu, n=4000):
    k = np.arange(1, n+1)-.5; g = k*np.pi/a; al = np.sqrt(6*(1-2*nu)/(1-nu))/t; b = np.sqrt(g*g+al*al)
    s = (np.tanh(g*a)/(g*a) - (1-3*(1-2*nu)/(g*g*t*t+6*(1-nu)))*np.tanh(b*a)/(b*a))/(k*np.pi)**2
    return 1 + 4*nu*nu/((1+nu)*(1-2*nu))*2*s.sum()   # the preprint prints 1-nu in Eq. 8, which misses the constrained limit
M = lambda nu: (1-nu)/((1+nu)*(1-2*nu))
for nu in (.3, .4, .45, .49, .499):
    print(f"  nu {nu}: fully constrained {M(nu):8.2f}; side/thickness 10, 50, 200:", *(f"{tsai(q/2, 1., nu):8.2f}" for q in (10, 50, 200)))
print("== glue, stiffness per area N/m^3: G/t, normal for a pad of 5 x 5 mm, normal fully constrained")
for name, E, nu, ts in (("2216 24C", 2*1.43*342e6, .43, (.05e-3, .1e-3, .5e-3)), ("2216 0C", 2*1.43*1500e6, .43, (.05e-3, .1e-3, .5e-3)),
        ("Milbond +20C", 23000*6894.757, .49, (.1e-3, .38e-3)), ("Milbond +70C", 1070*6894.757, .49, (.1e-3, .38e-3)), ("Milbond -50C", 85900*6894.757, .49, (.1e-3, .38e-3)),
        ("NOA 61", 150000*6894.757, .4, (.02e-3, .1e-3)), ("RTV566 nu .45", 4.2e6, .45, (.1e-3, 1e-3)), ("RTV566 nu .499", 4.2e6, .499, (.1e-3, 1e-3))):
    print(f"  {name:15s} E {E/1e6:8.1f} MPa G {E/2/(1+nu)/1e6:7.1f}", *(f"| t {t*1e3:.2f} mm: {E/2/(1+nu)/t:.1e} {E*tsai(2.5e-3, t, nu)/t:.1e} {E*M(nu)/t:.1e}" for t in ts))
print("== metal on metal: elastic length p/k um, and stick limit mu p/k")
for n, p, k in (("Ti DIC tangential", 70e6, (35e12, 45e12)), ("Ti ultrasound tangential", 70e6, (42e12, 224e12)), ("304 steel tangential", 60e6, (46e12, 67e12)), ("Al ultrasound normal 1 MPa", 1e6, (42e12,)), ("Al ultrasound normal 5 MPa", 5e6, (75e12,))):
    print("  ", n, *(f"{p/q*1e6:.3f}" for q in k))
print("== M3: stress area mm2", np.pi/4*(3-.9382*.5)**2, "axial stiffness, 6 mm grip, steel 200 GPa, N/m", 200e9*np.pi/4*(3-.9382*.5)**2*1e-6/6e-3)
ar = np.pi/4*(5.5**2-3.2**2)*1e-6; print("  ring 5.5/3.2 mm: area mm2", ar*1e6, "1000 N gives MPa", 1000/ar/1e6, "N/um for 1e13, 1e14:", ar*1e13/1e6, ar*1e14/1e6)
