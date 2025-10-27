# Evolution Simulator

A Godot 4 game with a C++ simulation core for evolutionary biology simulation in aquatic environments.

## Project Structure

```
EvolutionSim/
├── godot_project/      # Godot 4 project files
│   ├── scenes/         # Godot scene files
│   ├── scripts/        # GDScript files
│   └── assets/         # Images, sounds, etc.
├── native/             # C++ simulation core
│   ├── src/            # Source files
│   └── include/        # Header files
├── tools/              # Development tools and scripts
├── docs/               # Documentation
└── tests/              # Test suites
    ├── unit/           # Unit tests
    └── integration/    # Integration tests
```

## Getting Started

### Prerequisites

- Godot 4.x
- C++17 compatible compiler
- CMake 3.12+
- Python 3.8+ (for development tools)

### Building

1. Clone the repository
2. Initialize and update submodules
3. Build the GDExtension module
4. Open the Godot project

## Development

### Code Style

- C++: Follow the Google C++ Style Guide
- GDScript: Follow Godot's official style guide

### Testing

Run unit tests:
```bash
cd tests/unit
ctest
```

## License

[Your License Here]
