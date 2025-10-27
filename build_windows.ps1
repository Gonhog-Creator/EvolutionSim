<#
.SYNOPSIS
    Build script for Windows
.DESCRIPTION
    Builds the EvolutionSim GDExtension for Windows
.PARAMETER BuildType
    The build type (Debug or Release)
#>

param(
    [ValidateSet("Debug", "Release")]
    [string]$BuildType = "Release"
)

$ErrorActionPreference = "Stop"

# Set paths
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$NativeDir = Join-Path $ProjectRoot "native"
$BuildDir = Join-Path $NativeDir "build"
$GodotBinDir = Join-Path $ProjectRoot "godot_project\bin"

# Create build directory if it doesn't exist
if (-not (Test-Path $BuildDir)) {
    New-Item -ItemType Directory -Path $BuildDir | Out-Null
}

# Create Godot bin directory if it doesn't exist
if (-not (Test-Path $GodotBinDir)) {
    New-Item -ItemType Directory -Path $GodotBinDir | Out-Null
}

Write-Host "Building for Windows ($BuildType)..."

# Configure with CMake
Write-Host "Configuring CMake..."
Push-Location $BuildDir

try {
    # Check for Visual Studio generator
    $generator = "Visual Studio 17 2022"
    if (-not (Get-Command "cmake" -ErrorAction SilentlyContinue)) {
        throw "CMake is not in PATH. Please install CMake and add it to your PATH."
    }

    # Configure the project
    cmake .. -G $generator -A x64 -DCMAKE_BUILD_TYPE=$BuildType
    
    if ($LASTEXITCODE -ne 0) {
        throw "CMake configuration failed with exit code $LASTEXITCODE"
    }

    # Build the project
    Write-Host "Building project..."
    cmake --build . --config $BuildType
    
    if ($LASTEXITCODE -ne 0) {
        throw "Build failed with exit code $LASTEXITCODE"
    }

    # Copy the built library to the Godot project
    $sourceFile = if ($BuildType -eq "Debug") {
        $libName = "evolution_sim.windows.debug.x86_64.dll"
        Join-Path $BuildDir "bin\$libName"
    } else {
        $libName = "evolution_sim.windows.release.x86_64.dll"
        Join-Path $BuildDir "bin\$libName"
    }

    if (Test-Path $sourceFile) {
        $destFile = Join-Path $GodotBinDir $libName
        Copy-Item -Path $sourceFile -Destination $destFile -Force
        Write-Host "Build complete: $destFile"
    } else {
        Write-Warning "Expected output file not found: $sourceFile"
    }
}
finally {
    Pop-Location
}

Write-Host "Build completed successfully!" -ForegroundColor Green
