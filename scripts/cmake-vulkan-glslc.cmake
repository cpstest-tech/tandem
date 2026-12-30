if(NOT WIN32 AND NOT APPLE AND CMAKE_PROJECT_NAME STREQUAL "whisper.cpp")
    set(Vulkan_GLSLC_EXECUTABLE "${CMAKE_CURRENT_LIST_DIR}/glslc-wrapper.sh" CACHE FILEPATH "glslc wrapper for shaderc RTE16 bug" FORCE)
endif()
