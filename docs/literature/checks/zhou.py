r1,r2,r3,r4,r5,r6=.21,.03,.09,.06,.03,.21; k=[.76,.17,.97,.87]
def f(T,Te=0.):
    b,c,m,l=T
    return [(1-r1*(b-c))/k[0],(r1*(b-c)-r2*(c-Te)-r3*(c-m))/k[1],(r3*(c-m)-r4*(m-Te)-r5*(m-l))/k[2],(r5*(m-l)-r6*(l-Te))/k[3]]
T=[0.]*4;dt=.02;t=0;out={}
cs=1/(r2+r3*(r4+r5*r6/(r5+r6))/(r3+r4+r5*r6/(r5+r6)));ms=cs*r3/(r3+r4+r5*r6/(r5+r6));ls=ms*r5/(r5+r6)
print("steady rises board,case,mount end,lens end",cs+1/r1,cs,ms,ls)
marks=[10,20,30,50,60,100,150,200,230];t63=t95=None
for i in range(int(400/dt)):
    a=f(T);b=f([T[j]+dt/2*a[j] for j in range(4)]);c=f([T[j]+dt/2*b[j] for j in range(4)]);d=f([T[j]+dt*c[j] for j in range(4)])
    T=[T[j]+dt/6*(a[j]+2*b[j]+2*c[j]+d[j]) for j in range(4)];t+=dt
    if t63 is None and T[1]>=.632*cs:t63=t
    if t95 is None and T[1]>=.95*cs:t95=t
    for m in marks:
        if abs(t-m)<dt/2:print("t",m,[round(x,2) for x in T])
print("case t63",t63,"t95",t95,"(time unit of the paper, not stated)")
print("sum heat balance",r2*cs+r4*ms+r6*ls)
