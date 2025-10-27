# Building Evolution Simulator

This guide explains how to build the Evolution Simulator for both macOS and Windows.

## Prerequisites

### Common Requirements
- Git
- CMake 3.15 or later
- Godot 4.1 or later

### macOS Requirements
- Xcode Command Line Tools
- macOS 11.0 or later

### Windows Requirements
- Visual Studio 2022 with C++ workload
- Windows 10/11 SDK

## Building on macOS

1. **Clone the repository** (if you haven't already):
   ```bash
   git clone https://github.com/yourusername/EvolutionSim.git
   cd EvolutionSim
   ```

2. **Make the build script executable**:
   ```bash
   chmod +x build_mac.sh
   ```

3. **Build the project**:
   - For Release (recommended):
     ```bash
     ./build_mac.sh
     ```
   - For Debug:
     ```bash
     ./build_mac.sh debug
     ```

4. **Open in Godot**:
   - Launch Godot 4.1 or later
   - Click "Import" and select the `godot_project` folder
   - Click "Import & Edit"
   - Run the project (F5)

## Building on Windows

1. **Clone the repository** (if you haven't already):
   ```powershell
   git clone https://github.com/yourusername/EvolutionSim.git
   cd EvolutionSim
   ```

2. **Enable script execution** (if needed):
   ```powershell
   Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope Process
   ```

3. **Build the project**:
   - For Release (recommended):
     ```powershell
   .\build_windows.ps1
   ```
   - For Debug:
     ```powershell
   .\build_windows.ps1 -BuildType Debug
   ```

4. **Open in Godot**:
   - Launch Godot 4.1 or later
   - Click "Import" and select the `godot_project` folder
   - Click "Import & Edit"
   - Run the project (F5)

## Troubleshooting

### Common Issues

1. **CMake not found**:
   - Ensure CMake is installed and added to your system PATH
   - On Windows, you may need to restart your terminal after installation

2. **Build failures on macOS**:
   - Make sure Xcode Command Line Tools are installed:
     ```bash
     xcode-select --install
     ```

3. **Build failures on Windows**:
   - Ensure you have Visual Studio 2022 with C++ workload installed
   - Make sure you're running the script from a Developer Command Prompt for VS 2022

4. **Godot can't load the extension**:
   - Verify the library was copied to the correct location (`godot_project/bin/`)
   - Check the file names match those in `libevolution_sim.gdextension`
   - Ensure you're using the correct Godot version (4.1 or later)

## Development Workflow

1. Make changes to the C++ code in the `native/` directory
2. Rebuild using the appropriate script
3. Test in Godot
4. Repeat!

## Project Structure

- `native/`: C++ source code for the simulation core
- `godot_project/`: Godot project files and scripts
- `build_mac.sh`: macOS build script
- `build_windows.ps1`: Windows build script

## License

[Your License Here]
