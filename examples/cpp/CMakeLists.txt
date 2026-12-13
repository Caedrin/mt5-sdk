cmake_minimum_required(VERSION 3.16)
project(mt_trial_example LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable(mt_trial_example main.cpp)
if(UNIX AND NOT APPLE)
    target_link_libraries(mt_trial_example PRIVATE dl)
endif()
