package jsesh.render.draw;

import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.font.FontRenderContext;
import java.awt.image.BufferedImage;

import jsesh.glyphs.fonts.HieroglyphShapeRepository;
import jsesh.glyphs.fonts.PredefinedFonts;
import jsesh.mdcreader.MDCParserModelGenerator;
import jsesh.model.HieroglyphicText;
import jsesh.model.constants.TextDirection;
import jsesh.model.constants.TextOrientation;
import jsesh.parser.MDCSyntaxError;
import jsesh.render.context.JSeshRenderContext;
import jsesh.render.context.JSeshTechRenderContext;
import jsesh.render.style.JSeshStyle;
import jsesh.render.view.MDCView;
import jsesh.render.view.ViewBuilder;

/// Minimal headless harness for `jsesh.render.draw` tests without Swing UI.
final class RenderTestHelper {

    private static final HieroglyphShapeRepository SHAPES = PredefinedFonts.buildAllEmbeddedFonts();
    private static final JSeshTechRenderContext TECH_CONTEXT =
            new JSeshTechRenderContext(new FontRenderContext(null, true, true), 1.0);

    private JSeshStyle style = JSeshStyle.DEFAULT;
    private HieroglyphicText text = new HieroglyphicText();
    private MDCView view;
    private boolean showLineBreakMarks = false;
    private double scale = 2.0;

    RenderTestHelper() {
        rebuildView();
    }

    void setMDCText(String mdc) {
        try {
            text = new MDCParserModelGenerator().parse(mdc);
        } catch (MDCSyntaxError e) {
            throw new RuntimeException(e);
        }
        rebuildView();
    }

    JSeshStyle getJSeshStyle() {
        return style;
    }

    void setJSeshStyle(JSeshStyle style) {
        this.style = style;
        rebuildView();
    }

    void setTextDirection(TextDirection direction) {
        setJSeshStyle(style.copy().options(o -> o.textDirection(direction)).build());
    }

    void setTextOrientation(TextOrientation orientation) {
        setJSeshStyle(style.copy().options(o -> o.textOrientation(orientation)).build());
    }

    boolean isShowLineBreakMarks() {
        return showLineBreakMarks;
    }

    void setShowLineBreakMarks(boolean showLineBreakMarks) {
        this.showLineBreakMarks = showLineBreakMarks;
    }

    MDCView getView() {
        return view;
    }

    void paint(Graphics2D g) {
        Graphics2D g2d = (Graphics2D) g.create();
        RenderingHints hints = g2d.getRenderingHints();
        hints.put(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        hints.put(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        g2d.setRenderingHints(hints);
        g2d.scale(scale, scale);
        g2d.setColor(Color.BLACK);
        ViewDrawer drawer = new ViewDrawer();
        drawer.setShowLineBreakMarks(showLineBreakMarks);
        drawer.draw(g2d, renderContext(), TECH_CONTEXT, view);
        g2d.dispose();
    }

    BufferedImage renderToWhiteImage(int width, int height) {
        BufferedImage image = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setColor(Color.WHITE);
        g.fillRect(0, 0, width, height);
        paint(g);
        g.dispose();
        return image;
    }

    private JSeshRenderContext renderContext() {
        return new JSeshRenderContext(style, SHAPES);
    }

    private void rebuildView() {
        view = new ViewBuilder().buildView(text, renderContext(), TECH_CONTEXT);
    }
}
