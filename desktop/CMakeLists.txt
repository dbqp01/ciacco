cmake_minimum_required(VERSION 3.21)
project(CiaccoDesktop VERSION 5.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.12 REQUIRED COMPONENTS Quick QuickControls2 QuickEffects)

qt_standard_project_setup(REQUIRES 6.12)

qt_add_executable(ciacco_desktop
    src/main.cpp
)

qt_add_qml_module(ciacco_desktop
    URI Ciacco.Desktop
    VERSION 5.0
    QML_FILES
        qml/Main.qml
)

set(CIACCO_RUST_PROFILE "debug" CACHE STRING "Rust target profile directory (debug or release)")
set(CIACCO_RUST_TARGET_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../target/${CIACCO_RUST_PROFILE}")

if(MSVC)
    set(CIACCO_DESKTOP_FFI_LIB "${CIACCO_RUST_TARGET_DIR}/ciacco_desktop_ffi.lib")
else()
    set(CIACCO_DESKTOP_FFI_LIB "${CIACCO_RUST_TARGET_DIR}/libciacco_desktop_ffi.a")
endif()

target_include_directories(ciacco_desktop PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/../target/cxxbridge"
)

target_link_libraries(ciacco_desktop PRIVATE
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::QuickEffects
    "${CIACCO_DESKTOP_FFI_LIB}"
)

if(WIN32)
    target_link_libraries(ciacco_desktop PRIVATE ws2_32 advapi32 userenv bcrypt ntdll)
endif()

set_target_properties(ciacco_desktop PROPERTIES
    WIN32_EXECUTABLE TRUE
)
