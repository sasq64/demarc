# Added to amiberry's libretro/Makefile by scripts/build-amiberry-android.sh.
# The __ANDROID__ code in these is for amiberry's SDL app.
$(AMIBERRY_DIR)/src/osdep/amiberry.o $(AMIBERRY_DIR)/src/osdep/amiberry_filesys.o $(AMIBERRY_DIR)/src/inputdevice.o: FLAGS += -U__ANDROID__
$(TARGET): $(ANDROID_STUB)
LDFLAGS += -static-libstdc++
# bionic has forkpty in libc and no libutil.
LDFLAGS := $(filter-out -lutil,$(LDFLAGS))
# Size: -Os everywhere but the emulation hot paths.
HOT_OBJS := %/cpuemu_0.o %/cpuemu_11.o %/cpuemu_13.o %/cpuemu_20.o %/cpuemu_21.o \
	%/cpuemu_22.o %/cpuemu_23.o %/cpuemu_24.o %/cpuemu_31.o %/cpuemu_32.o %/cpuemu_33.o \
	%/cpuemu_34.o %/cpuemu_35.o %/cpuemu_40.o %/cpuemu_50.o %/cpustbl.o \
	%/newcpu.o %/newcpu_common.o %/cpummu.o %/cpummu30.o %/cpu_thread.o \
	%/custom.o %/drawing.o %/blitter.o %/blitfunc.o %/blittable.o %/audio.o \
	%/memory.o %/cia.o %/disk.o %/events.o %/fpp.o %/fpp_native.o %/fpp_softfloat.o \
	%/jit/compemu.o %/jit/compemu_support.o %/jit/compemu_fpp.o %/jit/compstbl.o \
	%/sound.o %/libretro.o %/amiberry_gfx.o %/libco.o
$(filter-out $(HOT_OBJS),$(OBJECTS)): FLAGS += -Os
# drawing.cpp's line renderers are half the core at -O3, a third less at -O2.
$(filter %/drawing.o,$(OBJECTS)): FLAGS += -O2
