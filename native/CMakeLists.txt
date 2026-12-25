cmake_minimum_required(VERSION 3.16)
project(omni_native VERSION 0.4.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_library(omni_native STATIC
    src/analyzer.cpp
    src/converters.cpp
    src/hasher.cpp
    src/pdf_engine.cpp
    src/image_ops.cpp
    src/data_engine.cpp
    src/doc_scan.cpp
    src/tool_locator.cpp
    src/image_enhance.cpp
    src/exif_inspector.cpp
)

target_include_directories(omni_native PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/include
)

enable_testing()
add_executable(omni_native_tests tests/test_native.cpp)
target_link_libraries(omni_native_tests PRIVATE omni_native)
add_test(NAME omni_native_tests COMMAND omni_native_tests)
