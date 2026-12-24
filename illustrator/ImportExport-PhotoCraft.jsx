#target illustrator
(function () {
    #include "ImportExport-PhotoCraft.jsxinc"
    try {
        photoCraft(File($.fileName).parent).show();
    } catch (error) {
        alert(String(error), "ImportExport-PhotoCraft");
    }
}());
