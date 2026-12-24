#target illustrator
(function () {
    #include "../dist/ImportExport-PhotoCraft/ImportExport-PhotoCraft.jsxinc"
    var root = new File($.fileName).parent.parent;
    var pc = photoCraft(new Folder(root + "/dist/ImportExport-PhotoCraft"));
    var dir = new Folder(root + "/target/ai-" + new Date().getTime());
    dir.create();
    var log = new File(dir + "/result.txt");
    log.encoding = "UTF-8";
    log.open("w");
    var original, reopened, flat, typeDoc, proof, p3;
    function check(condition, message) {
        if (!condition) throw Error(message);
        log.writeln("OK " + message);
    }
    function draw(doc, left, color) {
        var r = doc.artboards[0].artboardRect;
        var p = doc.pathItems.rectangle(r[1]-20, r[0]+left, 90, 60);
        var c = new RGBColor();
        c.red = color[0]; c.green = color[1]; c.blue = color[2];
        p.stroked = false; p.filled = true; p.fillColor = c;
    }
    var level = app.userInteractionLevel;
    try {
        app.userInteractionLevel = UserInteractionLevel.DONTDISPLAYALERTS;
        log.writeln(app.version + " " + app.locale);
        original = app.documents.add(DocumentColorSpace.RGB, 300, 120);
        log.writeln("Profile " + original.colorProfileName);
        original.layers[0].name = "空色";
        draw(original, 20, [10,110,235]);
        var top = original.layers.add();
        top.name = "测试 % 2";
        draw(original, 170, [240,70,25]);
        original.activeLayer = original.layers[1];
        top.visible = false;
        var layered = new File(dir + "/日本語 画板.pcraft");
        pc.write(original, layered, true);
        check(layered.exists && !top.visible && original.layers[1].visible, "export + restore");
        reopened = pc.read(layered, true).doc;
        check(reopened.layers.length === 2 && reopened.layers[0].name === top.name, "names + order");
        check(!reopened.layers[0].visible && reopened.layers[1].visible, "visibility");
        check(reopened.rasterItems.length === 2 && reopened.placedItems.length === 0, "embedded layers");
        check(reopened.width === 300 && reopened.height === 120, "dimensions");
        reopened.layers[0].visible = true;
        var out = new File(dir + "/flat.pcraft");
        pc.write(reopened, out, false);
        flat = pc.read(out, false).doc;
        check(flat.rasterItems.length === 1 && flat.placedItems.length === 0, "flat reimport");
        var rc = flat.artboards[0].artboardRect;
        var raster = flat.rasterItems[0];
        check(Math.abs(raster.left-rc[0])<0.01 && Math.abs(raster.top-rc[1])<0.01, "alignment");
        typeDoc = app.documents.add(DocumentColorSpace.RGB, 420, 270);
        log.writeln("RGB profile " + typeDoc.colorProfileName);
        var bounds = typeDoc.artboards[0].artboardRect;
        var font = app.textFonts.getByName("HiraginoSans-W4");
        function box(name, text, left, width, orientation) {
            var layer = typeDoc.layers.add();
            layer.name = name;
            var path = layer.pathItems.rectangle(bounds[1] - 20, bounds[0] + left, width, 220);
            path.stroked = path.filled = false;
            var tf = typeDoc.textFrames.areaText(path, orientation);
            tf.contents = text;
            tf.textRange.characterAttributes.textFont = font;
            tf.textRange.characterAttributes.size = 24;
            check(tf.kind === TextType.AREATEXT && tf.orientation === orientation, name);
        }
        typeDoc.layers[0].name = "効果";
        draw(typeDoc, 250, [25,140,244]);
        typeDoc.pathItems[0].applyEffect('<LiveEffect name="Adobe PSL Gaussian Blur"><Dict data="R blur 5 I PrevDres 72 "/></LiveEffect>');
        box("縦組み", "花と光の記録、春の風。", 275, 112, TextOrientation.VERTICAL);
        box("横組み", "日本語の文字ボックス。改行の位置を確認します。", 18, 180, TextOrientation.HORIZONTAL);
        var options = new ExportOptionsPNG24();
        options.transparency = true;
        options.artBoardClipping = true;
        options.antiAliasing = true;
        options.matte = false;
        app.redraw();
        typeDoc.exportFile(new File(dir + "/before.png"),ExportType.PNG24,options);
        var textFile = new File(dir + "/type.pcraft");
        pc.write(typeDoc, textFile, true);
        proof = pc.read(textFile, true).doc;
        check(proof.layers.length === 3 || (proof.layers.length === 2 && !proof.layers[1].visible && proof.layers[1].layers.length === 3), "text, effect and layer structure");
        proof.exportFile(new File(dir + "/after.png"),ExportType.PNG24,options);
        var wide = new File(root + "/target/P3.pcraft");
        if (wide.exists) {
            p3 = pc.read(wide, false).doc;
            log.writeln("Destination " + p3.colorProfileName);
            p3.exportFile(new File(dir + "/rgb.png"),ExportType.PNG24,options);
        }
        log.writeln("PASS");
    } catch (e) {
        log.writeln("FAIL " + e + " @ " + e.fileName + ":" + e.line + " " + $.stack);
    } finally {
        log.close();
        if (p3) p3.close(SaveOptions.DONOTSAVECHANGES);
        if (proof) proof.close(SaveOptions.DONOTSAVECHANGES);
        if (typeDoc) typeDoc.close(SaveOptions.DONOTSAVECHANGES);
        if (flat) flat.close(SaveOptions.DONOTSAVECHANGES);
        if (reopened) reopened.close(SaveOptions.DONOTSAVECHANGES);
        if (original) original.close(SaveOptions.DONOTSAVECHANGES);
        app.userInteractionLevel = level;
    }
}());
