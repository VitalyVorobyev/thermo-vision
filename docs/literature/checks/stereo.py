import numpy as np
from numpy import array, eye
def rot(ax,a):
    c,s=np.cos(a),np.sin(a)
    return {'x':array([[1,0,0],[0,c,-s],[0,s,c]]),'y':array([[c,0,s],[0,1,0],[-s,0,c]]),'z':array([[c,-s,0],[s,c,0],[0,0,1]])}[ax]
def proj(c,cx,cy,R,C,X):   # R: camera axes as columns in rig frame, C centre
    p=R.T@(X-C); return array([c*p[0]/p[2]+cx, c*p[1]/p[2]+cy])
def tri(c,B,ul,ur):        # nominal calibration, parallel pair, least squares rays (midpoint)
    dl=array([ul[0]/c,ul[1]/c,1]); dr=array([ur[0]/c,ur[1]/c,1]); C=array([B,0,0])
    A=np.stack([dl,-dr],1); s,_,_,_=np.linalg.lstsq(A,C,rcond=None)
    return (dl*s[0]+C+dr*s[1])/2
B,Z,c=0.1,1.0,0.008
def case(name,cl=c,cr=c,cxl=0,cxr=0,R=eye(3),dB=0,X=array([0.05,0,Z])):
    ul=proj(cl,cxl,0,eye(3),np.zeros(3),X); ur=proj(cr,cxr,0,R,array([B+dB,0,0]),X)
    P=tri(c,B,ul,ur); print(f"{name:42s} dZ={1e3*(P[2]-X[2]):+.3f} mm  dv={1e6*(ul[1]-ur[1]):+.3f} um")
al,si=23.6e-6,2.56e-6
case("nominal")
case("baseline +20K Al",dB=al*20*B)
g=(al-si)*20
case("principal distance both +20K",cl=c*(1+g),cr=c*(1+g))
case("bar gradient 1K/10mm (converge)",R=rot('y',-al*1*B/0.010)); print("angle urad",al*B/0.01*1e6, np.degrees(al*B/0.01))
case("0.01deg convergence",R=rot('y',-np.radians(0.01)))
case("sensor shift 1um right cam",cxr=1e-6)
off=array([0.05,0.2,Z])
for n,k in [("yaw 236urad",dict(R=rot('y',-2.36e-4))),("pitch 236urad",dict(R=rot('x',2.36e-4))),("roll 236urad",dict(R=rot('z',2.36e-4))),
            ("both c +420ppm",dict(cl=c*(1+g),cr=c*(1+g))),("one c +420ppm",dict(cr=c*(1+g))),("baseline",dict(dB=al*20*B))]:
    case("off-axis y=0.2: "+n,X=off,**k)
# lens table
f=0.025;u=0.5;N=2.8
v=f*u/(u-f);m=v/f-1
for mp in(1,2.7):
    for nm,df,dv in(("f only",5e-6*f,0),("mount only",0,23.6e-6*v),("both",5e-6*f,23.6e-6*v)):
        cc=v/mp+f*(1-1/mp); dc=dv/mp+(1-1/mp)*df
        print(mp,nm,"fx ppm/K",round((dc/cc-si)*1e6,2),"defocus um/K",round((dv-(1+m)**2*df)*1e6,3))
# gradient bending / layers / bimetal
print("kappa 2K,5mm:",24e-6*2/0.005,"slope",24e-6*2/0.005*0.06*1e6,"urad")
for n in(1,2,3,4,8):print(n,1-1/n**2)
t1=t2=1e-3;E1,E2=210e9,70e9;a1,a2=12e-6,24e-6;M=t1/t2;n=E1/E2
print("bimetal radius",1/(6*(a2-a1)*10*(1+M)**2/((t1+t2)*(3*(1+M)**2+(1+M*n)*(M*M+1/(M*n))))))
# zhou network
import numpy as np
R1,R2,R3,R4,R5,R6=.1,.055,.176,.052,.034,.049;K=array([.955,.061,.841,.718])
A=array([[-R1,R1,0,0],[R1,-R1-R2-R3,R3,0],[0,R3,-R3-R4-R5,R5],[0,0,R5,-R5-R6]]);b=array([1.,0,0,0])
ss=np.linalg.solve(-A,b); Kinv=np.diag(1/K); w,V=np.linalg.eig(Kinv@A)
T=lambda t: ss+ (V@np.diag(np.exp(w*t))@np.linalg.inv(V)@(-ss)).real
print("zhou steady",ss.round(2),"t=100",T(100).round(2),"tau",np.sort(-1/w.real).round(1))
print("heat balance", R2*ss[1]+R4*ss[2]+R6*ss[3])
d=0.765*T(100)[1]+1.709*T(100)[2]+1.706*T(100)[3]-0.746*T(100)[1]
print("ppm focal",d/105e3*1e6)
