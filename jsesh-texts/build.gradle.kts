description = """
    create a zip file containing the jsesh text library, in the app path .resources.jsesh-texts.zip
    """

plugins {
    id("jsesh.java-conventions")
}

val generatedResourcesDir = layout.buildDirectory.dir("generated/resources")

// The corpus now lives in the Rust port (`jsesh-rust/assets/jsesh-texts`);
// this module only packages it for the Java application.
val zipTexts = tasks.register<Zip>("zipTexts") {
    archiveFileName.set("jsesh-texts.zip")
    destinationDirectory.set(generatedResourcesDir.map { it.dir("jsesh/jseshtexts") })
    from("../jsesh-rust/assets")
}

sourceSets {
    main {
        resources.srcDir(generatedResourcesDir)
    }
}

tasks.named("processResources") {
    dependsOn(zipTexts)
}

