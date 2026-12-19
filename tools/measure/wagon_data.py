"""Same handcart via Blender's data API. Reuse an untransformed mesh per shape."""
from math import sin, cos, pi, tau
from functools import lru_cache

def make(v,f):
    m=bpy.data.meshes.new("Teil")
    m.from_pydata(v,[],f)
    m.update()
    return m

def place(mesh,xyz,rot):
    ob=bpy.data.objects.new('Teil',mesh)
    ob.location=xyz
    ob.rotation_euler=rot
    bpy.context.scene.collection.objects.link(ob)

@lru_cache(None)
def cube(a,b,h):
    return make([(a*x/2,b*y/2,h*z/2) for z in (-1,1) for x,y in [(-1,-1),(1,-1),(1,1),(-1,1)]],
                [(3,2,1,0),(4,5,6,7)]+[(j,(j+1)%4,(j+1)%4+4,j+4) for j in range(4)])

@lru_cache(None)
def turned(n,profile,close=False):
    v=[(r*cos(tau*j/n),r*sin(tau*j/n),z) for r,z in profile for j in range(n)]
    f=[]
    for k in range(len(profile) if close else len(profile)-1):
        a,b=k*n,(k+1)%len(profile)*n
        for i in range(n):
            j=(i+1)%n
            f.append((a+i,a+j,b+j,b+i))
    if not close:
        f += [tuple(reversed(range(n))),tuple(range(len(v)-n,len(v)))]
    return make(v,f)
h=pi/2
def b(a,d,t,x,y,z,r=(0,0,0)):
    place(cube(a,d,t),(x,y,z),r)
def c(r,l,n,x,y,z,i=0):
    profile=((r,-l/2),(r,l/2))+(((i,l/2),(i,-l/2)) if i else ())
    place(turned(n,profile,bool(i)),(x,y,z),(h,0,0))
for x in (-.58,.58):
    c(.038,1.04,36,x,0,.29)
    for s in (-1,1):
        y=s*.56
        c(.29,.08,60,x,y,.29,.247)
        c(.065,.08,60,x,y,.29)
        c(.075,.075,36,x,s*.34,.29,.038)
        place(turned(36,((.047,-.01),(.038,.01))),(x,s*.61,.29),(-s*h,0,0))
        for j in range(10):
            a=j*pi/5
            b(.182,.025,.032,x+.156*cos(a),y,.29+.156*sin(a),(h,-a,0))
for s in (-1,1):
    b(1.62,.085,.1,0,s*.34,.4)
    b(.08,.86,.1,s*.85,0,.4)
    for z in (.547,.665,.783):
        b(1.8,.036,.1,0,s*.462,z)
        b(.036,.888,.1,s*.882,0,z)
    for x in (-.8,0,.8):
        b(.054,.036,.42,x,s*.498,.66)
        for z in (.548,.782):c(.012,.012,12,x,s*.522,z)
    b(1.84,.066,.035,0,s*.463,.85)
    b(.06,.86,.035,s*.889,0,.85)
for i in range(8):b(1.8,.12,.042,0,i*.12-.42,.471)
b(.71,.08,.07,-1.24,0,.41)
place(turned(48,tuple((.08+.018*cos(j*pi/6),.018*sin(j*pi/6)) for j in range(12)),True),(-1.664,0,.41),(0,0,0))
