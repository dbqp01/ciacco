cmake_minimum_required(VERSION 3.21)
project(ciacco_native_bench LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.12 REQUIRED COMPONENTS Quick)

add_executable(ciacco_bench main.cpp)
target_link_libraries(ciacco_bench PRIVATE Qt6::Quick)
if(WIN32)
    target_link_libraries(ciacco_bench PRIVATE psapi)
endif()
target_compile_definitions(ciacco_bench PRIVATE
    MOCK_QML_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../mock/qml")
