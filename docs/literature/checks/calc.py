import numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sla, itertools
np.set_printoptions(precision=6)
print("== A gradient plate"); a=24e-6; dT=2.; h=5.; L=60.
k=a*dT/h; print("kappa",k,"1/mm R[m]",1/k/1e3,"slope urad",k*L*1e6,"sag um",k*L*L/2*1e3)
print("== N-layer curvature ratio")
for N in (1,2,3,4,8):
    z=np.linspace(-.5,.5,N+1); r=12*sum(((z[i]+z[i+1])/2)*(z[i+1]**2-z[i]**2)/2 for i in range(N)); print(N,r,1-1/N**2)
print("== bimetal")
def timo(E1,t1,a1,E2,t2,a2,dT):
    m=t1/t2;n=E1/E2;h=t1+t2
    return 6*(a2-a1)*dT*(1+m)**2/(h*(3*(1+m)**2+(1+m*n)*(m*m+1/(m*n))))
def lam(E1,t1,a1,E2,t2,a2,dT):
    A=E1*t1+E2*t2; z0,z1,z2=0,t1,t1+t2
    B=E1*(z1**2)/2+E2*(z2**2-z1**2)/2; D=E1*z1**3/3+E2*(z2**3-z1**3)/3
    N=dT*(E1*a1*t1+E2*a2*t2); M=dT*(E1*a1*z1**2/2+E2*a2*(z2**2-z1**2)/2)
    e,k=np.linalg.solve([[A,B],[B,D]],[N,M]); return k
for args in [(169e3/(1-.26),.3,2.62e-6,27.3e3/(1-.19),.5,14.5e-6,1.),(210e3,1.,12e-6,70e3,1.,24e-6,10.)]:
    k1,k2=timo(*args),lam(*args); print(k1,k2,"R mm",1/k1,"sag over r=8mm um",k1*64/2*1e3)
print("equal-E equal t: 1.5*da*dT/h", timo(1,1,0,1,1,12e-6,10),1.5*12e-5/2)
print("== athermal bond");ro=12.7
for n,ab,nu in (("2216",102,.43),("RTV566",200,.499)):
    ac,ao=24,7.1;f=nu/(1-nu);d=ab-(ac+ao)/2
    print(n,[round(ro*(ac-ao)/(ab-ac+c*f*d),3) for c in (0,2,1)])
print("== two posts tilt urad",24e-6*50*1/40*1e6)
print("== slip dT",.2*200/(16900*32*(24-13.5)*1e-6))
print("== constrained block MPa/K",70e3*24e-6/(1-.66), "uniaxial",70e3*24e-6)
print("== Klimchik cov"); a_=10;n=1331;s=5e-5
print("sigma/sqrt n",s/np.sqrt(n),"rot exact deg",np.degrees(s/np.sqrt(n*a_**2*(12)/(6*10)))) 
print("== rigid fit: weights")
rng=np.random.default_rng(1)
def fit(p,u,w):
    c=(w[:,None]*p).sum(0)/w.sum(); q=p-c; M=np.zeros((3,3)); b=np.zeros(3)
    for qi,ui,wi in zip(q,u,w): M+=wi*(qi@qi*np.eye(3)-np.outer(qi,qi)); b+=wi*np.cross(qi,ui)
    t=(w[:,None]*u).sum(0)/w.sum(); th=np.linalg.solve(M,b); r=u-t-np.cross(th,q); return c,t,th,np.sqrt((w*(r**2).sum(1)).sum()/w.sum())
# square face 20x20, bent by curvature k plus nonuniform mesh: dense in x>5
g=lambda x:(x[1:]+x[:-1])/2
x1=np.concatenate([np.linspace(-10,5,7)[:-1],np.linspace(5,10,21)]); y1=np.linspace(-10,10,11)
X,Y=np.meshgrid(g(x1),g(y1),indexing='ij'); W=np.outer(np.diff(x1),np.diff(y1)).ravel()
p=np.c_[X.ravel(),Y.ravel(),0*X.ravel()]; k=9.6e-6
u=np.zeros_like(p); u[:,2]=-k*(p[:,0]**2+p[:,1]**2)/2
for nme,w in (("node count",np.ones(len(p))),("area",W)):
    c,t,th,r=fit(p,u,w); t0=t+np.cross(th,-c); print(nme,"t at origin nm",t0*1e6,"rot urad",th*1e6,"rms resid nm",r*1e6)
print("mean sag exact nm", -k*(2*100/3)/2*1e6)
# uniform expansion: linear small fit rotation 0, residual
u=24e-6*10*p; c,t,th,r=fit(p,u,W); print("uniform exp rot",th,"trans at origin um",(t+np.cross(th,-c))*1e3,"rms um",r*1e3)
