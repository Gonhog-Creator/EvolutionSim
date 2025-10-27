#!/bin/bash

# Build script for macOS
# Usage: ./build_mac.sh [debug|release]

set -e

# Default build type is Release
BUILD_TYPE="Release"
if [ "$1" = "debug" ]; then
    BUILD_TYPE="Debug"
fi

echo "Building for macOS ($BUILD_TYPE)..."

# Create build directory if it doesn't exist
mkdir -p native/build
cd native/build

# Configure with CMake
echo "Configuring CMake..."
cmake .. -DCMAKE_BUILD_TYPE=$BUILD_TYPE \
         -DCMAKE_OSX_ARCHITECTURES="x86_64;arm64" \
         -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0

# Build the project
echo "Building project..."
cmake --build . --config $BUILD_TYPE

# Create output directory
mkdir -p ../../godot_project/bin

# Copy the built library to the Godot project
if [ "$BUILD_TYPE" = "Debug" ]; then
    cp bin/libevolution_sim.dylib ../../godot_project/bin/libevolution_sim.macos.debug.dylib
    echo "Debug build complete: godot_project/bin/libevolution_sim.macos.debug.dylib"
else
    cp bin/libevolution_sim.dylib ../../godot_project/bin/libevolution_sim.macos.release.dylib
    echo "Release build complete: godot_project/bin/libevolution_sim.macos.release.dylib"
fi

echo "Build completed successfully!"
