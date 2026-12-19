"""Self-contained Blender Workbench reference scripts, one execution per task.

Each concatenation is the exact script that gets counted AND executed.
Colors are precomputed linear RGB. Dimensions and framing are fixed by task.
"""

SETUP = """import bpy,os
from math import *
bpy.ops.wm.read_factory_settings(use_empty=True)
m=bpy.ops.mesh
c=bpy.context
s=c.scene
r=s.render
"""
PROGRAMS = {
    "oxide": """m.primitive_cylinder_add()
c.object.color=(0.361307,0.064803,0.035601,1)
bpy.ops.object.camera_add(location=(0,-5,0),rotation=(pi/2,0,0))
c.object.data.ortho_scale=2.26
r.resolution_x=r.resolution_y=256
""",
    "flange": """m.primitive_cylinder_add(vertices=64,radius=.25,depth=.06,end_fill_type='NOTHING')
c.object.modifiers.new('s','SOLIDIFY').thickness=.13
for i in range(8):
 a=i*pi/4
 m.primitive_cone_add(vertices=6,radius1=.022,radius2=.019,depth=.024,location=(.188*cos(a),.188*sin(a),.042),rotation=(0,0,a-pi/2))
for o in s.objects:o.color=(0.019382,0.226966,0.226966,1)
bpy.ops.object.camera_add(location=(0,0,1.054))
c.object.data.ortho_scale=.565
r.resolution_x=r.resolution_y=256
""",
    "ball": """m.primitive_uv_sphere_add(segments=48,ring_count=24)
c.object.color=(0.06301,0.138432,0.300544,1)
bpy.ops.object.camera_add(location=(0,-5,0),rotation=(pi/2,0,0))
c.object.data.ortho_scale=2.26
r.resolution_x=r.resolution_y=192
""",
    "stopper": """m.primitive_cone_add(vertices=24,radius1=1,radius2=.6,depth=2)
c.object.color=(0.658375,0.313989,0.056128,1)
bpy.ops.object.camera_add(location=(5,0,0),rotation=(pi/2,0,pi/2))
c.object.data.ortho_scale=3.39
r.resolution_x,r.resolution_y=192,128
""",
    "slab": """m.primitive_cube_add(scale=(1.5,1,.5))
c.object.color=(0.386429,0.64448,0.863157,1)
bpy.ops.object.camera_add(location=(0,7,0),rotation=(pi/2,0,pi))
c.object.data.ortho_scale=3.39
r.resolution_x,r.resolution_y=240,120
""",
    "two": """for x,rgb in [(-1,(0.401978,0.057805,0.090842,1)),(1,(0.132868,0.723055,0.318547,1))]:
 m.primitive_cube_add(size=1,location=(x,0,0))
 c.object.color=rgb
bpy.ops.object.camera_add(location=(0,0,6.5))
c.object.data.ortho_scale=3.39
r.resolution_x,r.resolution_y=192,96
""",
}
DRAW = """s.camera=c.object
s.camera.data.type='ORTHO'
r.engine='BLENDER_WORKBENCH'
s.display.shading.light='FLAT'
s.display.shading.color_type='OBJECT'
s.display.render_aa='OFF'
s.view_settings.view_transform='Standard'
r.film_transparent=True
r.dither_intensity=0
r.filepath=os.path.abspath('x.png')
bpy.ops.render.render(write_still=True)
"""
