import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kquickcontrols as KQuickControls
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: root
    twinFormLayouts: parentLayout

    property alias cfg_BackgroundColor: colorButton.color
    property alias cfg_BackgroundImage: imageField.text
    property alias cfg_CatCount: catCountSpin.value
    property string cfg_CatModels: "white_calico,orange_white,black_calico,white_gray,black_white,black"
    property alias cfg_CatScale: scaleSpin.value
    property alias formLayout: root

    readonly property var availableModels: [
        { id: "white_calico", label: "White Calico Cat" },
        { id: "orange_white", label: "Orange White Cat" },
        { id: "white_gray", label: "White Gray Cat" },
        { id: "black", label: "Black Cat" },
        { id: "orange", label: "Orange Cat" },
        { id: "black_calico", label: "Black Calico Cat" },
        { id: "black_white", label: "Black White Cat" }
    ]

    readonly property var defaultOrder: [
        "white_calico",
        "orange_white",
        "black_calico",
        "white_gray",
        "black_white",
        "black"
    ]

    function parsedModels() {
        var parts = (root.cfg_CatModels || "").split(",")
        var out = []
        for (var i = 0; i < 6; i++) {
            var val = (i < parts.length ? parts[i].trim() : "")
            var valid = false
            for (var j = 0; j < availableModels.length; j++) {
                if (availableModels[j].id === val) {
                    valid = true
                    break
                }
            }
            out.push(valid ? val : defaultOrder[i % defaultOrder.length])
        }
        return out
    }

    function modelIndexOf(id) {
        for (var i = 0; i < availableModels.length; i++) {
            if (availableModels[i].id === id) return i
        }
        return 0
    }

    function setCatModel(slot, modelId) {
        var arr = parsedModels()
        arr[slot] = modelId
        root.cfg_CatModels = arr.join(",")
    }

    KQuickControls.ColorButton {
        id: colorButton
        Kirigami.FormData.label: "Background Color:"
        dialogTitle: "Select Background Color"
    }

    RowLayout {
        Kirigami.FormData.label: "Background Image:"
        spacing: Kirigami.Units.smallSpacing

        QQC2.TextField {
            id: imageField
            Layout.fillWidth: true
            placeholderText: "Optional image file path..."
        }
        QQC2.Button {
            text: "Browse..."
            onClicked: fileDialog.open()
        }
        QQC2.Button {
            text: "Clear"
            enabled: imageField.text.length > 0
            onClicked: imageField.text = ""
        }
    }

    FileDialog {
        id: fileDialog
        title: "Choose Background Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.svg)"]
        onAccepted: {
            imageField.text = selectedFile.toString()
        }
    }

    QQC2.SpinBox {
        id: catCountSpin
        Kirigami.FormData.label: "Number of Cats:"
        from: 1
        to: 6
    }

    QQC2.SpinBox {
        id: scaleSpin
        Kirigami.FormData.label: "Scale:"
        from: 2
        to: 6
    }

    Kirigami.Separator {
        Kirigami.FormData.isSection: true
        Kirigami.FormData.label: "Cat Models"
    }

    Repeater {
        model: catCountSpin.value

        delegate: QQC2.ComboBox {
            required property int index
            Kirigami.FormData.label: "Cat " + (index + 1) + " Model:"
            model: root.availableModels
            textRole: "label"
            valueRole: "id"
            currentIndex: root.modelIndexOf(root.parsedModels()[index])
            onActivated: {
                root.setCatModel(index, root.availableModels[currentIndex].id)
            }
        }
    }
}
