import org.gradle.plugins.ide.eclipse.model.SourceFolder
import org.gradle.plugins.ide.eclipse.model.Classpath

description = "The core JSesh library"

plugins {
    java
    id("jsesh.java-conventions")
}

dependencies {
    implementation(project(":qenherkhopeshefUtils"))
    implementation(project(":mdwlexer"))
}

// Pass the build directory to the tests, so that they can create files there if needed.
// used to test bitmap creation.
tasks.test {
    systemProperty("java.awt.headless", "true")
    systemProperty("buildDir", layout.buildDirectory.get().asFile.absolutePath)
}

eclipse {
    classpath {
        file.whenMerged (Action<Classpath> {
            val generatedSourcesDir = layout.buildDirectory.dir("generated-sources").get().asFile
            generatedSourcesDir.listFiles() {
                f -> f.isDirectory
            } .forEach {
                d -> entries.add(SourceFolder(project.relativePath(d), null))
            }
            val generatedResourcesDir = layout.buildDirectory.dir("resources/main").get().asFile
            entries.add(SourceFolder(project.relativePath(generatedResourcesDir), null))
        })
    }
}
