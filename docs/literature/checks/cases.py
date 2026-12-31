from math import *
SB=5.670374419e-8
# T1 series/parallel
k=167.;L=.1;A=4e-4;Rb=L/(k*A);hc=3000.;Rc=1/(hc*A);Q=2.
print("T1 Rbar",Rb,"Rc",Rc,"series 2 bars+joint",2*Rb+Rc,"dT",Q*(2*Rb+Rc))
Rp=1/(1/(2*Rb+Rc)+1/(1/(5.*.01)));print("  parallel with hA=0.05 ->",Rp)
# T1b PCB effective
tc=70e-6;t=1.6e-3;print("PCB kin",(390*tc+.25*(t-tc))/t,"kth",t/(tc/390+(t-tc)/.25))
# T2 fin adiabatic tip
w=.02;th=.003;Lf=.1;h=10.;P=2*(w+th);Af=w*th;m=sqrt(h*P/(k*Af));M=sqrt(h*P*k*Af)
thb=10.;print("T2 m",m,"mL",m*Lf,"tip ratio",1/cosh(m*Lf),"Q",M*thb*tanh(m*Lf),"eff",tanh(m*Lf)/(m*Lf),"G",M*tanh(m*Lf), "one-lump Q",h*P*Lf*thb)
for n in (1,2,4,8,16,32):
    # FV cells: n cells, base half-cell
    dx=Lf/n;Gc=k*Af/dx;Ga=h*P*dx
    a=[0]*n;b=[0]*n;c=[0]*n;d=[0]*n
    for i in range(n):
        gl=2*Gc if i==0 else Gc; gr=Gc if i<n-1 else 0
        b[i]=gl+gr+Ga;a[i]=-gl if i else 0;c[i]=-gr;d[i]=gl*thb if i==0 else 0
    for i in range(1,n):
        f=a[i]/b[i-1];b[i]-=f*c[i-1];d[i]-=f*d[i-1]
    x=[0]*n;x[-1]=d[-1]/b[-1]
    for i in range(n-2,-1,-1):x[i]=(d[i]-c[i]*x[i+1])/b[i]
    q=2*Gc*(thb-x[0]);print("   n",n,"Q",q,"rel err",q/(M*thb*tanh(m*Lf))-1)
# T3 lumped warm up: camera
C=.09*900;R=10.;P_=2.5;tau=R*C
print("T3 C",C,"tau",tau,"min",tau/60,"dTss",P_*R,"T(600)",P_*R*(1-exp(-600/tau)),"t95 min",-log(.05)*tau/60)
# T4 two-node transient: sensor/board C1 -G12- housing C2 -G2- amb
C1,C2,G12,G2,Pw=20.,80.,.25,.10,2.5
a11=-G12/C1;a12=G12/C1;a21=G12/C2;a22=-(G12+G2)/C2
tr=a11+a22;det=a11*a22-a12*a21;disc=sqrt(tr*tr-4*det);l1=(tr+disc)/2;l2=(tr-disc)/2
th2=Pw/G2;th1=th2+Pw/G12
# theta(t)=ss + c1 v1 e^l1t + c2 v2 e^l2t ; v=(a12, l-a11)
v1=(a12,l1-a11);v2=(a12,l2-a11)
D=v1[0]*v2[1]-v2[0]*v1[1];c1=(-th1*v2[1]+th2*v2[0])/D;c2=(-v1[0]*th2+v1[1]*th1)/D
f=lambda t:(th1+c1*v1[0]*exp(l1*t)+c2*v2[0]*exp(l2*t),th2+c1*v1[1]*exp(l1*t)+c2*v2[1]*exp(l2*t))
print("T4 ss",th1,th2,"l",l1,l2,"tau",-1/l1,-1/l2)
for t in (0,60,300,900,3600):print("   t",t,f(t))
print("  amps node1",c1*v1[0],c2*v2[0],"node2",c1*v1[1],c2*v2[1],"det",det,"dtcrit explicit",2/abs(l2))
# rk4 check
x=[0,0];dt=.5
def g(x):return (a11*x[0]+a12*x[1]+Pw/C1,a21*x[0]+a22*x[1])
for i in range(600):
    k1=g(x);k2=g([x[j]+dt/2*k1[j] for j in(0,1)]);k3=g([x[j]+dt/2*k2[j] for j in(0,1)]);k4=g([x[j]+dt*k3[j] for j in(0,1)])
    x=[x[j]+dt/6*(k1[j]+2*k2[j]+2*k3[j]+k4[j]) for j in(0,1)]
print("  rk4 t=300",x)
# T5 network with convection + radiation nonlinear: box 60x29x29 camera free
A=2*(.0603*.029*2)+2*.029*.029;Ta=296.15;eps=.9;Hh=.029
def air(Tf):
    # U.S. Standard Atmosphere 1976, Eqs. 51 and 53, dry air 1 atm
    R=287.053;mu=1.458e-6*Tf**1.5/(Tf+110.4);rho=101325/(R*Tf);kk=2.64638e-3*Tf**1.5/(Tf+245.4*10**(-12/Tf));cp=3.5*R
    return kk,mu/rho,kk/(rho*cp)
def hcc(Ts,H):
    Tf=(Ts+Ta)/2;kk,nu,al=air(Tf);Ra=9.80665/Tf*(Ts-Ta)*H**3/(nu*al);Pr=nu/al
    return kk/H*(.68+.670*Ra**.25/(1+(.492/Pr)**(9/16))**(4/9)),Ra
def bal(Ts,e): 
    return A*(hcc(Ts,Hh)[0]*(Ts-Ta)+e*SB*(Ts**4-Ta**4))
def solve(P,e):
    lo,hi=Ta+1e-6,Ta+300
    for _ in range(200):
        md=(lo+hi)/2
        if bal(md,e)<P:lo=md
        else:hi=md
    return lo
for P in (1.,2.5,4.):
  for e in (.05,.9):
    Ts=solve(P,e);hcv,Ra=hcc(Ts,Hh);hr=e*SB*(Ts**2+Ta**2)*(Ts+Ta)
    print("T5 A",A,"P",P,"eps",e,"dT",Ts-Ta,"h_c",hcv,"Ra",Ra,"h_r",hr,"R",(Ts-Ta)/P)
print("  balluff 10K/W -> h_tot",1/(10*A))
# churchill at .3m dT30 check, various sizes
Ta=293.15
print("AHTT check",hcc(323.15,.3))
for H in (.02,.03,.05,.1,.3):
  print("  H",H,[round(hcc(293.15+d,H)[0],2) for d in(2,5,10,20,30)])
# T6 fixed linear: hr linearisation error
for d in (5,20,40):
    Tm=296.15+d/2;print("hr lin rel err dT",d,(4*SB*Tm**3)/(SB*((296.15+d)**2+296.15**2)*(2*296.15+d))-1,"with Tm=Ta",(4*SB*296.15**3)/(SB*((296.15+d)**2+296.15**2)*(2*296.15+d))-1, "hr",4*SB*Tm**3)
# T7 gap: conduction onset
for d in (.002,.005,.01,.02):
    kk,nu,al=air(305.);print("gap",d,"Ra(dT=20)",9.80665/305*20*d**3/(nu*al),"k/d",kk/d)
# Biot
print("Bi camera housing Al wall 3mm h=10",10*.003/167,"plastic",10*.003/.2,"FR4 thickness 0.8mm",10*.0008/.3,"FR4 lateral h L^2/(k t) L=25mm kin 17.4",10*2*.0125**2/(17.4*1.6e-3),"glass R=10mm",10*.01/1.114, "Al bar 0.3m L^2/alpha/pi^2 s",.3**2/6.9e-5/pi**2)
print("Al bar 0.5 m: internal R L/kA vs surface 1/hA: 20x20mm h=10: hPL^2/(kA)",10*.08*.5**2/(167*4e-4))
# CMY
kpsi=167.;sig=1.6e-6*sqrt(2)*1.25;m_=.1*sqrt(2)
for PP in (.1,1,5):
  print("CMY P MPa",PP,1.25*kpsi*m_/sig*(PP/1100)**.95,"1969",1.45*kpsi*m_/sig*(PP/1100)**.985)
# Hale eq2.1 check combos
print("Hale p-norm n=10",10**(1/1.22),(10+sqrt(10))/2,10**(1/1.33),sqrt(10*sqrt(10)))
# collinearity
for r in (0,.9,.99,.999):print("VIF rho",r,1/(1-r*r),sqrt(1/(1-r*r)))
# sphere/cube
for n in (2,3,5,10,12):print("vol ratio",n,pi**(n/2)/gamma(n/2+1)/2**n)
# mode-timescale mismatch compensation: single housing sensor
print("OAT done")
# polymer CTE at 20C
fits={"PEEK":(4.637e-5,-5.55e-8,-7.355e-11,1.5704e-11),"PMMA":(6.439e-5,5.082e-7,1.8051e-10,-3.9088e-11),"PC":(5.570e-5,1.8084e-7,9.060e-11),"Invar36":(1.535e-6,1.291e-9)}
for k_,c in fits.items():print(k_,[round(sum(a*T**i for i,a in enumerate(c))*1e6,2) for T in(0,20,60)])
