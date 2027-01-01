"""Radiation in a closed box: one mean radiant temperature against the exact radiosity of its walls, and the error if the air shares it."""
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
def compare(A,V,finish,n=300):   # rms error of the heat of the walls, random T^4; finish() gives the emissivities
    g=gaps(A);w=[]
    for _ in range(n):
        e=finish();E=[r.uniform(0,1) for _ in A];q=exact(A,V,e,E);s=star(A,e,E,g)
        w.append(math.sqrt(sum((x-y)**2 for x,y in zip(q,s))/sum(x*x for x in q)))
    w.sort();return 'median %.1f %% max %.1f %%'%(100*w[n//2],100*w[-1])
print('each wall painted (0.9) or bare (0.1) at random')
for dims in ((1,1,1),(2,1.5,1),(6,4,1),(10,1,1)): print(dims,compare(*box(dims),lambda:[r.choice((.1,.9)) for _ in range(6)]))
# a thin board in the middle of a long box, per length: view factors by rays, points evenly and sin(angle) evenly
def hanging(W,H,w,n=300):
    ends=[((-W/2,-H/2),(1,0),(0,1),W),((-W/2,H/2),(1,0),(0,-1),W),((-W/2,-H/2),(0,1),(1,0),H),((W/2,-H/2),(0,1),(-1,0),H),((-w/2,0),(1,0),(0,1),w),((-w/2,0),(1,0),(0,-1),w)]
    V=[[0]*5 for _ in range(5)]
    for i,(o,t,m,L) in enumerate(ends):
        for a in range(n):
            s0=(a+.5)/n*L;x,y=o[0]+s0*t[0],o[1]+s0*t[1]
            for b in range(n):
                sn=2*(b+.5)/n-1;c=math.sqrt(1-sn*sn);dx,dy=c*m[0]+sn*t[0],c*m[1]+sn*t[1]
                hits=[((-H/2-y)/dy,0) if dy<0 else (9e9,0),((H/2-y)/dy,1) if dy>0 else (9e9,1),((-W/2-x)/dx,2) if dx<0 else (9e9,2),((W/2-x)/dx,3) if dx>0 else (9e9,3)]
                d,j=min(hits)
                if i<4 and y*dy<0 and -y/dy<d and abs(x-y/dy*dx)<w/2: j=4
                V[min(i,4)][j]+=1/n/n*(.5 if i>3 else 1)
    A=[W,W,H,H,2*w]
    X=[[(A[i]*V[i][j]+A[j]*V[j][i])/2 for j in range(5)] for i in range(5)]
    print('  reciprocity %.1e'%max(abs(A[i]*V[i][j]-A[j]*V[j][i]) for i in range(5) for j in range(5)),'sum %.1e'%max(abs(sum(X[i])/A[i]-1) for i in range(5)))
    return A,[[X[i][j]/A[i] for j in range(5)] for i in range(5)]
for dims in ((2,1,1.5),(4,1,3)):
    A,V=hanging(*dims)
    W,H,w=dims;strings=(math.hypot(H/2,(w+W)/2)-math.hypot(H/2,(W-w)/2))/w
    print('board in a long box',dims,'to top and bottom %.4f, by crossed strings %.4f'%(V[4][0]+V[4][1],strings))
    print('  random: painted in bare',compare(A,V,lambda:[.1]*4+[.9]),'| all painted',compare(A,V,lambda:[.9]*5))
    for name,e in (('painted in bare',[.1]*4+[.9]),('all painted',[.9]*5)):   # board at 1, walls within 0 to 0.2
        w=[]
        for _ in range(300):
            E=[r.uniform(0,.2) for _ in range(4)]+[1];w.append(abs(star(A,e,E,gaps(A))[4]/exact(A,V,e,E)[4]-1))
        print('  hot board, similar walls,',name+': heat of the board off by at most %.1f %%'%(100*max(w)))
# temperatures: equal powers in any set of walls, a film, a way to the room, radiation linear near 300 K. Largest error over the largest rise
k=4*5.670374419e-8*300**3
def inverse(M):
    n=len(M);return list(zip(*[solve(M,[float(i==j) for i in range(n)]) for j in range(n)]))
for dims in ((1,1,1),(2,1.5,1),(6,4,1),(10,1,1)):
    A,V=box(dims);e=[.9]*6;g=gaps(A);t=sum(A);unit=[[float(i==j) for i in range(6)] for j in range(6)];out=[]
    Q=[[exact(A,V,e,u) for u in unit],[star(A,e,u,g) for u in unit]]
    for film in (.5,1,4,8):
        w=0
        for way in (.5,2,5,10,50):
            M=[inverse([[k*q[j][i]+(film+way)*A[i]*(i==j)-film*A[i]*A[j]/t for j in range(6)] for i in range(6)]) for q in Q]
            for p in range(1,64):
                x,y=[[sum(v for j,v in enumerate(row) if p>>j&1) for row in m] for m in M];w=max(w,max(abs(a-b) for a,b in zip(x,y))/max(x))
        out.append('film %g: %.1f %%'%(film,100*w))
    print(dims,'temperatures',out)
# rejected: one node for air and radiation. Board 0.02 m2, box 0.1 m2 listed as 1, 2 or 6 equal surfaces, film 4, all near 300 K
for own,finish in ((.9,.9),(.1,.9),(.9,.1)):
    for n in (1,2,6):
        A=[.02]+[.1/n]*n;e=[own]+[finish]*n;G=[k*a/((1-y)/y+z+1e-12) for a,y,z in zip(A,e,gaps(A))];f=[4*a for a in A]
        row=lambda c:1/(1/c[0]+1/sum(c[1:]))
        print('shared node, board %.1f box %.1f in %d: %+.0f %% heat'%(own,finish,n,100*(row([x+y for x,y in zip(G,f)])/(row(G)+row(f))-1)))
