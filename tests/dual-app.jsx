#target photoshop
(function () {
    var root = File($.fileName).parent.parent;
    var work = new Folder(root + "/target/dual-app/documents");
    var report = new File(work + "/photoshop-status.txt");
    var home = new Folder(root + "/dist/ImportExport-PhotoCraft");
    $.evalFile(new File(home + "/ImportExport-PhotoCraft.jsxinc"));
    var plugin = importExportPhotoCraft(home);
    var c = charIDToTypeID;
    var s = stringIDToTypeID;
    var parent, child;
    var previousDialogs = app.displayDialogs;
    var status;

    function setBrightness(layer, brightness, contrast) {
        app.activeDocument.activeLayer = layer;
        var ref = new ActionReference();
        ref.putEnumerated(c("AdjL"), c("Ordn"), c("Trgt"));
        var values = new ActionDescriptor();
        values.putInteger(c("Brgh"), brightness);
        values.putInteger(c("Cntr"), contrast);
        values.putBoolean(s("useLegacy"), false);
        var change = new ActionDescriptor();
        change.putReference(c("null"), ref);
        change.putObject(c("T   "), c("BrgC"), values);
        executeAction(c("setd"), change, DialogModes.NO);
    }

    function setShadow(layer, distance) {
        app.activeDocument.activeLayer = layer;
        var ref = new ActionReference();
        ref.putProperty(c("Prpr"), c("Lefx"));
        ref.putEnumerated(c("Lyr "), c("Ordn"), c("Trgt"));
        var current = executeActionGet(ref);
        var effects = current.getObjectValue(c("Lefx"));
        var multiKey = s("dropShadowMulti");
        if (effects.hasKey(multiKey)) {
            var list = effects.getList(multiKey);
            var edited = new ActionList();
            for (var i = 0; i < list.count; i++) {
                var item = list.getObjectValue(i);
                if (i === 0) item.putUnitDouble(c("Dstn"), c("#Pxl"), distance);
                edited.putObject(list.getObjectType(i), item);
            }
            effects.putList(multiKey, edited);
        } else {
            var shadow = effects.getObjectValue(c("DrSh"));
            shadow.putUnitDouble(c("Dstn"), c("#Pxl"), distance);
            effects.putObject(c("DrSh"), effects.getObjectType(c("DrSh")), shadow);
        }
        var change = new ActionDescriptor();
        change.putReference(c("null"), ref);
        change.putObject(c("T   "), c("Lefx"), effects);
        executeAction(c("setd"), change, DialogModes.NO);
    }

    function readControl(name) {
        var file = new File(work + "/" + name);
        if (!file.exists || !file.open("r")) return "";
        try { return file.read().replace(/\s+$/, ""); }
        finally { file.close(); }
    }

    function linkedAsset() {
        var name = readControl("asset.txt") === "external.psb" ? "external.psb" : "external.psd";
        return new File(work + "/" + name);
    }

    function assertLinked(layer) {
        var ref = new ActionReference();
        ref.putProperty(s("property"), s("smartObject"));
        ref.putIdentifier(s("layer"), layer.id);
        var descriptor = executeActionGet(ref).getObjectValue(s("smartObject"));
        if (!descriptor.hasKey(s("linked")) || !descriptor.getBoolean(s("linked"))) {
            throw Error("Photoshop external link was converted");
        }
        return descriptor;
    }

    function verifyLinkedEdit() {
        var layer = findLayer(parent, "External asset");
        var descriptor = assertLinked(layer);
        var asset = linkedAsset();
        if (!descriptor.hasKey(s("link")) || descriptor.getPath(s("link")).fsName !== asset.fsName) {
            throw Error("The smart object points to a different file");
        }
        parent.activeLayer = layer;
        var bounds = layer.bounds;
        var x = (bounds[0].as("px") + bounds[2].as("px")) / 2;
        var y = (bounds[1].as("px") + bounds[3].as("px")) / 2;
        var mark = parent.colorSamplers.add([UnitValue(x, "px"), UnitValue(y, "px")]);
        var rgb = mark.color.rgb;
        var pixel = [rgb.red, rgb.green, rgb.blue];
        mark.remove();
        if (descriptor.hasKey(s("linkChanged")) && descriptor.getBoolean(s("linkChanged"))) {
            throw Error("The linked content is still marked out of date after import");
        }
        executeAction(s("placedLayerEditContents"), new ActionDescriptor(), DialogModes.NO);
        child = app.activeDocument;
        var edited = findLayer(child, "PhotoCraft linked child");
        if (child.id === parent.id || child.fullName.fsName !== asset.fsName || !edited ||
            Math.abs(edited.opacity - 62) > 1 ||
            !findLayer(child, "PhotoCraft cyan marker")) throw Error("The external Photoshop document lost PhotoCraft's edits");
        child.close(SaveOptions.DONOTSAVECHANGES);
        child = null;
        app.activeDocument = parent;
        if (pixel[0] > 75 || pixel[1] < 160 || pixel[2] < 200) {
            throw Error("The parent still displays outdated linked pixels: " + pixel);
        }
        return "PhotoCraft source layers and parent RGB " + pixel + "\n" +
            plugin.write(new File(work + "/linked-final.pcraft"), true, false, true);
    }

    function verifyReturn() {
        var group = parent.layerSets.getByName("Editable");
        var text = group.artLayers.getByName("Type");
        if (text.kind !== LayerKind.TEXT || text.textItem.contents !== "PhotoCraft return: caf\u00e9") {
            throw Error("PhotoCraft text edit was lost");
        }
        if (group.artLayers.getByName("Contrast").kind !== LayerKind.BRIGHTNESSCONTRAST) {
            throw Error("The adjustment is no longer editable");
        }
        assertLinked(findLayer(parent, "External asset"));
        var smart = findLayer(parent, "Smart");
        parent.activeLayer = smart;
        executeAction(s("placedLayerEditContents"), new ActionDescriptor(), DialogModes.NO);
        child = app.activeDocument;
        if (child.id === parent.id || child.activeLayer.name !== "PhotoCraft return child" ||
            Math.abs(child.activeLayer.opacity - 67) > 1) throw Error("PhotoCraft smart object edit was lost");
        child.close(SaveOptions.DONOTSAVECHANGES);
        child = null;
        app.activeDocument = parent;
        return plugin.write(new File(work + "/ps-final.pcraft"), true, false, true);
    }

    function findLayer(container, name) {
        for (var i = 0; i < container.layers.length; i++) {
            var layer = container.layers[i];
            if (layer.name === name) return layer;
            if (layer.typename === "LayerSet") {
                var nested = findLayer(layer, name);
                if (nested) return nested;
            }
        }
        return null;
    }

    try {
        app.displayDialogs = DialogModes.NO;
        var mode = readControl("phase.txt");
        if (mode === "link-verify") {
            parent = plugin.read(new File(work + "/linked-return.pcraft"), false).document;
            status = "PASS LINK " + app.version + "\n" + verifyLinkedEdit();
            return status;
        }
        if (mode === "verify") {
            parent = plugin.read(new File(work + "/pc-return.pcraft"), false).document;
            status = "PASS RETURN " + app.version + "\n" + verifyReturn();
            return status;
        }
        var input = new File(work + "/pc-origin.pcraft");
        var loaded = plugin.read(input, false);
        parent = loaded.document;
        plugin.write(new File(work + "/ps-imported.pcraft"), true, false, false);
        var group = parent.layerSets.getByName("Editable");
        var text = group.artLayers.getByName("Type");
        if (text.kind !== LayerKind.TEXT) throw Error("Text is not editable");
        text.textItem.contents = "Photoshop: caf\u00e9 \u65e5\u672c\u8a9e";
        if (text.textItem.contents !== "Photoshop: caf\u00e9 \u65e5\u672c\u8a9e") throw Error("Unicode was changed before export");
        text.textItem.size = UnitValue(23, "pt");
        setBrightness(group.artLayers.getByName("Contrast"), 38, 52);
        setShadow(group.artLayers.getByName("Vector"), 17);

        var smart = findLayer(parent, "Smart");
        if (smart.kind !== LayerKind.SMARTOBJECT) throw Error("Smart object is not editable");
        parent.activeLayer = smart;
        executeAction(s("placedLayerEditContents"), new ActionDescriptor(), DialogModes.NO);
        child = app.activeDocument;
        if (child.id === parent.id) throw Error("Embedded document did not open");
        child.activeLayer.name = "Photoshop child";
        child.activeLayer.opacity = 81;
        child.save();
        child.close(SaveOptions.DONOTSAVECHANGES);
        child = null;
        app.activeDocument = parent;
        parent.activeLayer = smart;
        var blur = new ActionDescriptor();
        blur.putUnitDouble(c("Rds "), c("#Pxl"), 4.25);
        executeAction(c("GsnB"), blur, DialogModes.NO);
        var place = new ActionDescriptor();
        place.putPath(c("null"), linkedAsset());
        place.putBoolean(s("linked"), true);
        executeAction(s("placeEvent"), place, DialogModes.NO);
        parent.activeLayer.name = "External asset";

        var options = new PhotoshopSaveOptions();
        options.layers = true;
        options.embedColorProfile = true;
        options.maximizeCompatibility = true;
        parent.saveAs(new File(work + "/ps-native.psd"), options, true, Extension.LOWERCASE);
        var reply = plugin.write(new File(work + "/ps-edited.pcraft"), true, false, true);
        status = "PASS " + app.version + "\n" + loaded.warnings + "\n" + reply;
    } catch (error) {
        status = "FAIL line " + error.line + " " + error;
    } finally {
        if (child && (!parent || child.id !== parent.id)) child.close(SaveOptions.DONOTSAVECHANGES);
        if (parent) parent.close(SaveOptions.DONOTSAVECHANGES);
        app.displayDialogs = previousDialogs;
        if (report.open("w")) {
            report.encoding = "UTF-8";
            report.writeln(status);
            report.close();
        }
    }
    return status;
}());
