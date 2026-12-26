#target photoshop
function photoshopCheck() {
    var root = File($.fileName).parent.parent;
    var home = new Folder(root + "/dist/ImportExport-PhotoCraft");
    $.evalFile(new File(home + "/ImportExport-PhotoCraft.jsxinc"));
    var plugin = importExportPhotoCraft(home);
    var work = new Folder(root + "/target/ps-check-" + new Date().getTime());
    if (!work.create()) throw Error("temp");
    var source, reopened, flat, sample, check16, hdr, check32, editable, edited, smart, notes = [];
    var compatibility = app.preferences.maximizeCompatibility;
    var startCount = app.documents.length, dialogs = app.displayDialogs;
    function check(condition, reason) { if (!condition) throw Error(reason); }
    try {
        app.documents.add(UnitValue(319,"px"), UnitValue(177,"px"), 144, "Check", NewDocumentMode.RGB, DocumentFill.TRANSPARENT);
        source = app.activeDocument;
        var red = new SolidColor();
        red.rgb.hexValue = "DE4422";
        source.activeLayer.name = "赤・红色";
        source.selection.select([[11,13],[110,13],[110,80],[11,80]]);
        source.selection.fill(red);
        source.selection.deselect();
        var top = source.artLayers.add();
        top.name = "非表示";
        source.selection.selectAll();
        source.selection.fill(red);
        source.selection.deselect();
        top.opacity = 60;
        top.blendMode = BlendMode.MULTIPLY;
        top.visible = false;
        var file = new File(work + "/日本語 中文 %25.pcraft");
        app.preferences.maximizeCompatibility = QueryStateType.NEVER;
        notes.push(plugin.write(file, false, false, true, function () {
            throw Error("Unexpected appearance difference on the 8-bit fixture");
        }));
        check(app.preferences.maximizeCompatibility === QueryStateType.NEVER, "Compatibility preference");
        app.preferences.maximizeCompatibility = compatibility;
        check(file.exists && app.activeDocument.id === source.id && source.name === "Check", "Export mutated source");
        var loaded = plugin.read(file, false);
        reopened = loaded.document;
        notes.push(loaded.warnings);
        check(reopened.width.as("px") === 319 && reopened.height.as("px") === 177, "Size");
        check(Math.abs(reopened.resolution - 144) < 0.1, "Resolution " + reopened.resolution);
        check(reopened.layers.length === 2, "Layer count " + reopened.layers.length);
        check(reopened.layers[1].name === "赤・红色", "Name " + reopened.layers[1].name);
        check(reopened.layers[0].visible === false, "Visibility");
        check(Math.abs(reopened.layers[0].opacity - 60) < 1, "Opacity " + reopened.layers[0].opacity);
        check(reopened.layers[0].blendMode === BlendMode.MULTIPLY, "Blend");
        check(reopened.layers[1].bounds[0].as("px") === 11, "Transparency");
        check(reopened.colorProfileName === source.colorProfileName, "ICC");
        notes.push(plugin.write(new File(work + "/second.pcraft"), false, false));
        flat = plugin.read(file, true).document;
        check(flat.layers.length === 1, "Merged read");
        notes.push(plugin.write(new File(work + "/flat.pcraft"), false, true));
        sample = plugin.read(new File(home + "/Orbit.pcraft"), false).document;
        function verify16(doc) {
            check(doc.bitsPerChannel === BitsPerChannelType.SIXTEEN, "Depth " + doc.bitsPerChannel);
            check(doc.colorProfileName.indexOf("P3") >= 0, "Display P3 " + doc.colorProfileName);
            check(doc.layerSets.length === 1, "Group count");
            check(doc.layerSets[0].layers.length === 4, "Group contents");
            check(doc.layerSets[0].layers[0].name === "卫星", "Group order");
            check(!doc.layers[1].visible, "Hidden background");
        }
        verify16(sample);
        var file16 = new File(work + "/16.pcraft");
        notes.push(plugin.write(file16, false, false));
        check16 = plugin.read(file16, false).document;
        verify16(check16);
        var compact = new File(work + "/compact.pcraft");
        notes.push(plugin.write(compact, false, false, false));
        var broken = new File(work + "/broken.pcraft");
        check(broken.open("w"), "Broken test file");
        broken.write("PK");
        broken.close();
        var beforeBatch = app.documents.length;
        var batchNotes = plugin.readFiles([file, broken, compact], false);
        try {
            check(app.documents.length === beforeBatch + 2, "Batch open count");
            check(batchNotes.indexOf("broken.pcraft") >= 0, "Batch open error");
            verify16(app.activeDocument);
        } finally {
            while (app.documents.length > beforeBatch) app.activeDocument.close(SaveOptions.DONOTSAVECHANGES);
        }
        app.documents.add(UnitValue(48, "px"), UnitValue(32, "px"), 72,
            "RGB 32", NewDocumentMode.RGB, DocumentFill.TRANSPARENT, 1, BitsPerChannelType.THIRTYTWO);
        hdr = app.activeDocument;
        hdr.selection.select([[5,5], [22,5], [22,15], [5,15]]);
        hdr.selection.fill(red);
        hdr.selection.deselect();
        hdr.activeLayer.opacity = 62;
        var file32 = new File(work + "/32.pcraft");
        var hdrNotes = plugin.write(file32, false, false, false, function (pixels) {
            throw Error("Unexpected 32-bit appearance difference at " + pixels + " pixels");
        });
        check(!hdrNotes, "32-bit export warning " + hdrNotes);
        check32 = plugin.read(file32, false).document;
        check(check32.bitsPerChannel === BitsPerChannelType.THIRTYTWO, "Lost 32-bit depth");
        check(check32.layers.length === 1 && Math.abs(check32.layers[0].opacity - 62) < 1, "32-bit layer opacity");
        var fixtures = new Folder(root + "/target/host-fixtures");
        editable = plugin.read(new File(fixtures + "/editable.pcraft"), false).document;
        var group = editable.layerSets[0];
        var text = group.layers[0];
        check(text.kind === LayerKind.TEXT && text.textItem.contents === "Größe!", "Editable text");
        check(text.textItem.font === "ArialMT", "Photoshop font identity " + text.textItem.font);
        check(group.layers[1].kind === LayerKind.BRIGHTNESSCONTRAST && group.layers[1].grouped, "Editable clipped adjustment");
        check(group.layers[2].kind === LayerKind.SOLIDFILL, "Editable vector shape");
        text.textItem.contents = "Edited in Photoshop";
        var editedFile = new File(work + "/edited.pcraft");
        notes.push(plugin.write(editedFile, false, false, false));
        edited = plugin.read(editedFile, false).document;
        check(edited.layerSets[0].layers[0].textItem.contents === "Edited in Photoshop", "Text edit survived");
        check(edited.layerSets[0].layers[1].kind === LayerKind.BRIGHTNESSCONTRAST, "Adjustment survived");
        check(edited.layerSets[0].layers[2].kind === LayerKind.SOLIDFILL, "Shape survived");
        smart = plugin.read(new File(fixtures + "/linked.pcraft"), false).document;
        check(smart.activeLayer.kind === LayerKind.SMARTOBJECT, "Editable smart object");
        notes.push(plugin.write(new File(work + "/smart.pcraft"), false, false, false));
        check(app.displayDialogs === dialogs, "Dialog mode");
    } catch (e) {
        return "FAIL line " + e.line + " " + e + " " + e.fileName + " " + work.fsName;
    } finally {
        app.preferences.maximizeCompatibility = compatibility;
        if (smart) smart.close(SaveOptions.DONOTSAVECHANGES);
        if (edited) edited.close(SaveOptions.DONOTSAVECHANGES);
        if (editable) editable.close(SaveOptions.DONOTSAVECHANGES);
        if (check32) check32.close(SaveOptions.DONOTSAVECHANGES);
        if (hdr) hdr.close(SaveOptions.DONOTSAVECHANGES);
        if (check16) check16.close(SaveOptions.DONOTSAVECHANGES);
        if (sample) sample.close(SaveOptions.DONOTSAVECHANGES);
        if (flat) flat.close(SaveOptions.DONOTSAVECHANGES);
        if (reopened) reopened.close(SaveOptions.DONOTSAVECHANGES);
        if (source) source.close(SaveOptions.DONOTSAVECHANGES);
    }
    check(app.documents.length === startCount, "Document leak");
    return "PASS " + app.version + " " + work.fsName + " " + notes.join(" / ");
}
var status;
try { status = photoshopCheck(); } catch (err) { status = "FAIL " + err + " " + err.line; }
var report = new File(File($.fileName).parent.parent + "/target/photoshop-result.txt");
report.encoding = "UTF-8";
if (report.open("w")) { report.writeln(status); report.close(); }
status;

