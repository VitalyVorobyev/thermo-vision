# thermo-elastic bending of a free bar, T = G z ; exact: u=aG(xz,yz,(z^2-x^2-y^2)/2)
import numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sla
E,nu,al=70e3,.33,24e-6; lam=E*nu/(1+nu)/(1-2*nu);mu=E/2/(1+nu)
D=np.zeros((6,6));D[:3,:3]=lam;D[range(3),range(3)]+=2*mu;D[range(3,6),range(3,6)]=mu
G=2/5.; Lx,Ly,Lz=100.,10.,5.
def mesh(nx,ny,nz):
    x,y,z=np.linspace(0,Lx,nx+1),np.linspace(-Ly/2,Ly/2,ny+1),np.linspace(-Lz/2,Lz/2,nz+1)
    P=np.array([(a,b,c) for a in x for b in y for c in z]);I=lambda i,j,k:(i*(ny+1)+j)*(nz+1)+k;T=[]
    import itertools
    for i in range(nx):
        for j in range(ny):
            for k in range(nz):
                for s in itertools.permutations(range(3)):
                    v=[i,j,k];t=[I(*v)]
                    for d in s: v[d]+=1;t.append(I(*v))
                    T.append(t)
    return P,np.array(T)
def run(n,order):
    P,T=mesh(*n)
    if order==2:
        ed={};P=list(P);T2=[]
        for t in T:
            r=list(t)
            for a,b in ((0,1),(1,2),(0,2),(0,3),(1,3),(2,3)):
                e=tuple(sorted((t[a],t[b])))
                if e not in ed: ed[e]=len(P);P.append((P[e[0]]+P[e[1]])/2)
                r.append(ed[e])
            T2.append(r)
        T=np.array(T2);P=np.array(P)
    a,b=.5854101966249685,.1381966011250105
    qp=[(np.full(4,.25),1.)] if order==1 else [(np.array([a if i==j else b for i in range(4)]),.25) for j in range(4)]
    N=len(P);ne=T.shape[1];rows=[];cols=[];vals=[];F=np.zeros(3*N)
    for t in T:
        X=P[t[:4]];M=np.c_[np.ones(4),X];inv=np.linalg.inv(M);V=abs(np.linalg.det(M))/6;gl=inv[1:].T
        K=np.zeros((3*ne,3*ne));f=np.zeros(3*ne)
        for l,w in qp:
            if order==1: g=gl;zq=l@X[:,2]
            else:
                g=[(4*l[i]-1)*gl[i] for i in range(4)]+[4*(l[p]*gl[q]+l[q]*gl[p]) for p,q in ((0,1),(1,2),(0,2),(0,3),(1,3),(2,3))];g=np.array(g);zq=l@X[:,2]
            B=np.zeros((6,3*ne))
            for i in range(ne):
                gx,gy,gz=g[i];B[:,3*i:3*i+3]=[[gx,0,0],[0,gy,0],[0,0,gz],[gy,gx,0],[0,gz,gy],[gz,0,gx]]
            e0=al*G*zq*np.array([1,1,1,0,0,0]);K+=B.T@D@B*V*w;f+=B.T@D@e0*V*w
        d=np.array([3*i+c for i in t for c in range(3)]);F[d]+=f
        rows.append(np.repeat(d,len(d)));cols.append(np.tile(d,len(d)));vals.append(K.ravel())
    K=sp.csr_matrix((np.concatenate(vals),(np.concatenate(rows),np.concatenate(cols))),shape=(3*N,3*N))
    ex=al*G*np.c_[P[:,0]*P[:,2],P[:,1]*P[:,2],(P[:,2]**2-P[:,0]**2-P[:,1]**2)/2]
    # isostatic support, 6 dof at exact values: 3-2-1 on corner nodes
    find=lambda q:np.argmin(((P-q)**2).sum(1))
    A,Bn,C=find((0,-Ly/2,-Lz/2)),find((0,Ly/2,-Lz/2)),find((0,-Ly/2,Lz/2))
    fx=np.array([3*A,3*A+1,3*A+2,3*Bn,3*Bn+2,3*C]);U=np.zeros(3*N);U[fx]=ex.ravel()[fx]
    fr=np.setdiff1d(np.arange(3*N),fx);U[fr]=sla.spsolve(K[fr][:,fr].tocsc(),(F-K@U)[fr]);U=U.reshape(-1,3)
    r0=abs(P[:,0])<1e-9;r1=abs(P[:,0]-Lx)<1e-9
    # end-face rotation about y difference = slope
    sl=lambda m,W:np.polyfit(P[m,2],W[m,0],1)[0]
    s=(sl(r1,U)-sl(r0,U))/(sl(r1,ex)-sl(r0,ex))
    print(f"P{order} {n} dof {3*N} end-face rotation / exact = {s:.4f}  max nodal err/max disp = {abs(U-ex).max()/abs(ex).max():.2e}")
for n in ((10,1,1),(20,2,1),(20,2,2),(40,4,2),(40,4,4),(80,8,4)): run(n,1)
for n in ((4,1,1),(10,1,1),(20,2,1)): run(n,2)
