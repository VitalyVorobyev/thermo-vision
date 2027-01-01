"""Radiation in a closed box: one mean radiant temperature against the exact radiosity of its walls."""
import math, random
def gaps(a):
    """1/F_i of Carroll's star network, exact solution"""
    big=max(range(len(a)),key=lambda i:a[i]); n=len(a); rest=sum(a)-a[big]
    if a[big]>=rest: return [0.0 if i==big else 1.0 for i in range(n)]
    r=lambda u,i: math.sqrt(max(0,1-4*a[i]*u))
    minor=lambda u,skip=-1: sum((1-r(u,i))/2 for i in range(n) if i!=skip)
    top=1/(4*a[big]); plus=minor(top)<1
    g=(lambda u:(1+r(u,big))/2+minor(u,big)-1) if plus else (lambda u:minor(u)-1)
    lo,hi=0.0,top
    for _ in range(200):
        m=(lo+hi)/2; v=g(m)
        if (v>0)==plus: lo=m
        else: hi=m
    u=(lo+hi)/2
    return [(1-r(u,i))/2 if (plus and i==big) else (1+r(u,i))/2 for i in range(n)]
# check by definition F=1/(1-aF/S)
for a in ([1,1],[1,2],[1,1,1,1,1,1],[3,2,2],[4,1,2,2]):
    g=gaps(a); 
    if 0 not in g:
        F=[1/x for x in g];S=sum(x*y for x,y in zip(a,F));print(a,[round(x,4) for x in g],max(abs(x-1/(1-y*x/S)) for x,y in zip(F,a)))
    else: print(a,g)
def solve(M,b):
    n=len(b);M=[r[:]+[x] for r,x in zip(M,b)]
    for i in range(n):
        p=max(range(i,n),key=lambda k:abs(M[k][i]));M[i],M[p]=M[p],M[i]
        for k in range(n):
            if k!=i:
                f=M[k][i]/M[i][i];M[k]=[x-f*y for x,y in zip(M[k],M[i])]
    return [M[i][n]/M[i][i] for i in range(n)]
def exact(a,V,e,E):   # net heat of each wall, radiosity
    n=len(a);M=[[(1 if i==j else 0)-(1-e[i])*V[i][j] for j in range(n)] for i in range(n)]
    J=solve(M,[e[i]*E[i] for i in range(n)]);return [a[i]*(J[i]-sum(V[i][j]*J[j] for j in range(n))) for i in range(n)]
def star(a,e,E,g):
    c=[x/((1-y)/y+z) if (1-y)/y+z>0 else 1e12 for x,y,z in zip(a,e,g)];m=sum(x*y for x,y in zip(c,E))/sum(c);return [x*(y-m) for x,y in zip(c,E)]
# box a x b x c: view factors of parallel and perpendicular rectangles
def par(x,y):
    X,Y=x,y;return 2/(math.pi*X*Y)*(math.log(math.sqrt((1+X*X)*(1+Y*Y)/(1+X*X+Y*Y)))+X*math.sqrt(1+Y*Y)*math.atan(X/math.sqrt(1+Y*Y))+Y*math.sqrt(1+X*X)*math.atan(Y/math.sqrt(1+X*X))-X*math.atan(X)-Y*math.atan(Y))
def box(dims):
    A=[];V=[[0]*6 for _ in range(6)];axes=[0,0,1,1,2,2]
    area=lambda ax: math.prod(dims[i] for i in range(3) if i!=ax)
    op=[par(*[dims[i]/dims[ax] for i in range(3) if i!=ax]) for ax in range(3)]
    A=[area(ax) for ax in axes]
    # exchange areas: sum to others = A(1-op); by symmetry G01,G02,G12 per pair of faces
    s=[area(ax)*(1-op[ax])/2 for ax in range(3)]; G={(0,1):(s[0]+s[1]-s[2])/2,(0,2):(s[0]+s[2]-s[1])/2,(1,2):(s[1]+s[2]-s[0])/2}
    for i in range(6):
        for j in range(6):
            if i!=j: V[i][j]=op[axes[i]] if axes[i]==axes[j] else G[tuple(sorted((axes[i],axes[j])))]/A[i]
    return A,V
print('cube opposite',box((1,1,1))[1][0][1])
r=random.Random(3)
for dims in ((1,1,1),(2,1.5,1),(6,4,1),(10,1,1)):
    A,V=box(dims);g=gaps(A);out=[]
    for eps in (.05,.5,.85):
        w=[]
        for _ in range(300):
            E=[r.uniform(0,1) for _ in A];q=exact(A,V,[eps]*6,E);s=star(A,[eps]*6,E,g)
            w.append(math.sqrt(sum((x-y)**2 for x,y in zip(q,s))/sum(x*x for x in q)))
        w.sort();out.append('%.2f: median %.1f %% max %.1f %%'%(eps,100*w[150],100*w[-1]))
    print(dims,out)
