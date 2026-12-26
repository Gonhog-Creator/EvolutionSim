"""Dense three-link swimmer in real water, to check src/stroke.rs.

Written separately from the Rust version: vectors and a general solver instead
of components and elimination. Needs numpy. Prints forward distance after eight
seconds at two step rates for the three cases in the Rust test.
"""
import numpy as np

L_REAL, NU, D = 0.04, 1.0e-6, 0.3
RHO = 4 / (np.pi * D * D)


def acc(u,q,p,ph,S,le,wi,nu):
    le=np.array(le);wi=np.array(wi);A=np.array([[-1/3,-.5,-1/6],[1/6,0,-1/6],[1/6,.5,1/3]]);lam=np.log(6/D)
    xs,ws=np.polynomial.legendre.leggauss(5);xs=xs/2;ws=ws/2
    th=q[2:];w=u[2:];t=np.c_[np.cos(th),np.sin(th)];n=np.c_[-t[:,1],t[:,0]];M=np.zeros((5,5));R=np.zeros(5)
    for i in range(3):
        J=np.zeros((2,5));J[0,0]=J[1,1]=1;J[:,2:]=(A[i]*le)*n.T
        a0=-((A[i]*le*w*w)*t.T).sum(1);v=J@u;vt=v@t[i];vn=v@n[i];ma=wi[i]**2*le[i];d=D*wi[i]
        r=xs*le[i];vv=vn+w[i]*r;fl=-(4*np.pi*RHO*nu/(lam+.5)*vv+.5*RHO*d*1.1*abs(vv)*vv)*le[i]*ws
        F=(fl.sum()+ma*w[i]*vt)*n[i]+(-(2*np.pi*RHO*nu/(lam-.5)*vt+.5*RHO*np.pi*d*1.328*np.sqrt(nu/3*abs(vt))*vt)*le[i]+ma*vn*w[i])*t[i]
        K=np.eye(2)+ma*np.outer(n[i],n[i]);M+=J.T@K@J;R+=J.T@(F-K@a0);R[2+i]+=(fl*r).sum()-ma*vt*vn;M[2+i,2+i]+=(1+ma)*le[i]**2/12
    for h,e in enumerate((S*np.sin(p),S*np.sin(p+ph))):
        b=th[h+1]-th[h];rt=w[h+1]-w[h];s=np.sign(e);m=e*np.clip(1-s*b,0,1)*np.clip(1-s*rt*.075/5,0,1.3)
        m-=5*b+.45*rt+400*(b-np.clip(b,-1,1));R[2+h]-=m;R[3+h]+=m
    return np.linalg.solve(M,R)
def go(dt,ph,S=60,f=1.5,size=1.,le=(1,1,1),wi=(1,1,1),T=8):
    nu=NU/((L_REAL*size/3)**2);u=np.zeros(5);q=np.zeros(5);W=2*np.pi*f
    for k in range(round(T/dt)):
        a=lambda u,q,t:acc(u,q,W*t,ph,S,le,wi,nu);t=k*dt
        um=u+a(u,q,t)*dt/2;qm=q+u*dt/2;u=u+a(um,qm,t+dt/2)*dt;q=q+um*dt
    return q[0]

for case in (
    dict(ph=np.pi / 2),
    dict(ph=1.0, size=0.25, le=(1.3, 0.8, 1.1), wi=(0.7, 1.4, 1.2)),
    dict(ph=1.2, S=100, f=3),
):
    print(case, [round(float(go(dt, **case)), 3) for dt in (1 / 120, 1 / 960)])
