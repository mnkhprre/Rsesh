/*
 * HieroglyphDatabaseRepository.java
 *
 * Created on 27 sept. 2007, 17:40:08
 *
 * To change this template, choose Tools | Templates
 * and open the template in the editor.
 */
package jsesh.defaults;

import java.io.IOException;
import java.io.InputStream;

import org.xml.sax.SAXException;

import jsesh.glyphs.io.SignDescriptionBuilderToHieroglyphDatabaseAdapter;
import jsesh.glyphs.io.SignDescriptionReader;
import jsesh.glyphs.resources.EmbeddedGlyphsPathResources;
import jsesh.glyphs.signdata.DefaultHieroglyphDatabase;
import jsesh.glyphs.signdata.HieroglyphDatabase;
import jsesh.signcodes.HieroglyphCodesSource;

/**
 * A collection of factory methods to initialize a hieroglyph database.
 * 
 * @author rosmord
 */
public class HieroglyphDatabaseFactory {

    private HieroglyphDatabaseFactory() {}

    /**
     * Build a hieroglyph database without user-defined descriptions.
     * 
     * It will include the codes from the given hieroglyphCodesSource and the default descriptions.
     * @param hieroglyphCodesSource
     * @return
     */
    public static HieroglyphDatabase buildPlainDefault(HieroglyphCodesSource hieroglyphCodesSource) {
        DefaultHieroglyphDatabase database = new DefaultHieroglyphDatabase(hieroglyphCodesSource);
        addEmbeddedDescriptionsTo(database);        
        return database;
    }

    /**
     * Read the XML files containing the JSesh official signs descriptions.
     */
    private static void addEmbeddedDescriptionsTo(DefaultHieroglyphDatabase database) {
        try {
            SignDescriptionBuilderToHieroglyphDatabaseAdapter adapter = new SignDescriptionBuilderToHieroglyphDatabaseAdapter(
                    database);
            SignDescriptionReader reader = new SignDescriptionReader(
                    adapter);
            try (InputStream in1 = EmbeddedGlyphsPathResources.getSignsDescriptionXML();) {
                if (in1 != null) {
                    reader.readSignDescription(in1);
                } else {
                    throw new RuntimeException(
                            "Standard Sign description file not found - it's a bug in JSesh distribution. Please report");
                }
            }
        } catch (IOException | RuntimeException | SAXException e) {
            throw new RuntimeException("Standard sign description resource is corrupt.", e);
        }
    }
}
