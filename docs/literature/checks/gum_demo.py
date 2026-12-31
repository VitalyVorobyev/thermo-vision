# steady rise of box: dT=P/(U A); log-sensitivities and MC vs GUM for lognormal joint
import random,math,statistics as s
random.seed(1)
# camera on bracket: P splits into film path Ga and joint+bracket path 1/(1/Gc+1/Gb)
P,Ga,Gc,Gb=2.5,0.10,0.5,0.15
f=lambda P,Ga,Gc,Gb:P/(Ga+1/(1/Gc+1/Gb))
y=f(P,Ga,Gc,Gb);print("nominal",y)
rel=dict(P=.10,Ga=.25,Gc=math.log(3),Gb=.10)
base=[P,Ga,Gc,Gb];S=[]
for i,n in enumerate(("P","Ga","Gc","Gb")):
    a=base[:];b=base[:];a[i]*=1.0001;b[i]*=.9999
    S.append((math.log(f(*a))-math.log(f(*b)))/(2e-4));print(n,"log sens",round(S[-1],4),"contrib rel",round(S[-1]*rel[n],4))
print("GUM rel u",math.sqrt(sum((S[i]*rel[n])**2 for i,n in enumerate(rel))))
N=400000;Y=[]
for _ in range(N):
    Y.append(f(*[base[i]*math.exp(rel[n]*random.gauss(0,1)) for i,n in enumerate(rel)]))
Y.sort();m=s.fmean(Y);print("MC mean",m,"sd",s.pstdev(Y),"95%",Y[int(.025*N)],Y[int(.975*N)])
u=y*math.sqrt(sum((S[i]*rel[n])**2 for i,n in enumerate(rel)));print("GUM 95%",y-1.96*u,y+1.96*u)
for g in (.05,.15,.5,1.5,5,20): print("Gc",g,"dT",round(f(P,Ga,g,Gb),3))
