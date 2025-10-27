cmake_minimum_required(VERSION 3.12)
project(EvolutionSim VERSION 0.1.0 LANGUAGES CXX)

# Set C++ standard
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Find required packages
find_package(Threads REQUIRED)

# Add source files
file(GLOB_RECURSE SOURCES 
    "src/*.cpp"
)

# Add include directories
include_directories(
    ${CMAKE_CURRENT_SOURCE_DIR}/include
)

# Create GDExtension library
add_library(evolution_sim SHARED ${SOURCES})
target_link_libraries(evolution_sim PRIVATE Threads::Threads)

# Set output directory
set_target_properties(evolution_sim PROPERTIES
    LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin
    RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin
)

# Platform-specific settings
if(WIN32)
    target_compile_definitions(evolution_sim PRIVATE "WIN32" "_WINDOWS")
    target_link_options(evolution_sim PRIVATE /SUBSYSTEM:WINDOWS)
elseif(UNIX AND NOT APPLE)
    target_compile_options(evolution_sim PRIVATE -fPIC)
    target_link_options(evolution_sim PRIVATE -Wl,-rpath,'$ORIGIN')
elseif(APPLE)
    target_compile_options(evolution_sim PRIVATE -fPIC)
    target_link_options(evolution_sim PRIVATE -Wl,-rpath,@loader_path)
endif()

# Install target
install(TARGETS evolution_sim
    LIBRARY DESTINATION bin
    RUNTIME DESTINATION bin
    ARCHIVE DESTINATION lib
)

# Add tests if enabled
option(BUILD_TESTS "Build tests" OFF)
if(BUILD_TESTS)
    enable_testing()
    add_subdirectory(tests)
endif()
