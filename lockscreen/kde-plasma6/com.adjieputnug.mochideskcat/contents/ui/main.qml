import QtQuick
import org.kde.plasma.plasmoid

WallpaperItem {
    id: root

    readonly property int catCount: Math.max(1, Math.min(6, root.configuration.CatCount || 2))
    readonly property int catScale: Math.max(2, Math.min(6, root.configuration.CatScale || 4))
    readonly property var defaultOrder: [
        "white_calico",
        "orange_white",
        "black_calico",
        "white_gray",
        "black_white",
        "black"
    ]
    readonly property var validModels: [
        "white_calico",
        "orange_white",
        "white_gray",
        "black",
        "orange",
        "black_calico",
        "black_white"
    ]
    readonly property var musicPoses: [
        "dance",
        "guitar0",
        "guitar1",
        "guitar2",
        "dj",
        "synth",
        "drum"
    ]
    readonly property var fightWords: ["POW!", "BAM!", "BONK!", "RUSUH!", "MEOW!"]
    readonly property var hurtWords: ["OUCH!", "ADUH!", "OWW!"]
    readonly property var careWords: ["CARE!", "GET WELL!", "SORRY!", "OBAT!"]

    property int simTick: 0

    function modelForSlot(idx) {
        var raw = (root.configuration.CatModels || "").split(",")
        if (idx < raw.length) {
            var candidate = raw[idx].trim()
            if (validModels.indexOf(candidate) !== -1) {
                return candidate
            }
        }
        return defaultOrder[idx % defaultOrder.length]
    }

    accentColor: root.configuration.BackgroundColor

    Rectangle {
        anchors.fill: parent
        color: root.configuration.BackgroundColor
    }

    Image {
        anchors.fill: parent
        visible: root.configuration.BackgroundImage.length > 0
        source: root.configuration.BackgroundImage
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }

    Repeater {
        id: catRepeater
        model: root.catCount

        Item {
            id: catItem
            required property int index

            readonly property string catId: root.modelForSlot(index)
            readonly property int unitW: (stateMode === "keyboard") ? 40 : 32
            readonly property int spriteW: unitW * root.catScale
            readonly property int spriteH: 32 * root.catScale + 24
            readonly property real floorY: Math.max(24, root.height - spriteH - 8 + root.catScale * 2)

            width: spriteW
            height: spriteH
            y: floorY
            z: stateMode === "fight" ? 20 : (stateMode === "bed" ? 5 : 10 + index)

            // Full state machine matching the Mochi Desk Cat desktop app
            // States: walk | sit | keyboard | jump | sleep | popcorn | dance | guitar0 | guitar1 | guitar2 | dj | synth | drum | fight | injured | bed
            property string stateMode: {
                var init = ["keyboard", "walk", "popcorn", "guitar0", "dance", "sit"]
                return init[index % init.length]
            }
            property int dir: index % 2 === 0 ? 1 : -1
            property int tick: index * 19
            property int stateTicks: 65 + index * 20
            property int heartTicks: 0
            property int fightCount: 0
            property int fightCooldown: 50 + index * 30
            property int fightCenterX: 0
            property int fightCenterY: 0
            property int fightOpponent: -1
            property bool fightLoser: false
            property int caringFor: -1
            property int musicIdx: index % root.musicPoses.length

            property string bubbleText: ""
            property int bubbleTicks: 0
            property color bubbleBg: "#f222222e"
            property color bubbleBorder: "#ffd646"

            // Parabolic jump arc state
            property real jumpStartX: 0
            property real jumpTargetX: 0
            property int jumpStep: 0
            property int jumpTotalSteps: 22

            Component.onCompleted: {
                var span = Math.max(160, root.width - spriteW - 40)
                if (root.catCount <= 1) {
                    x = Math.max(16, (root.width - spriteW) * 0.72)
                } else {
                    x = 20 + ((index * span) / Math.max(1, root.catCount - 1)) * 0.85
                }
                y = floorY
                fightCenterX = x
                fightCenterY = y
            }

            onFloorYChanged: {
                if (stateMode !== "jump" && stateMode !== "bed" && stateMode !== "fight") {
                    y = floorY
                }
            }

            function frameUrl(frameName) {
                return Qt.resolvedUrl("../images/" + catId + "/" + frameName + ".png")
            }

            function showBubble(text, ticks, bg, border) {
                bubbleText = text
                bubbleTicks = ticks
                bubbleBg = bg
                bubbleBorder = border
            }

            readonly property string activeFrame: {
                var t = tick
                if (stateMode === "keyboard") {
                    return "kb_" + (Math.floor(t / 5) % 4)
                }
                if (stateMode === "walk") {
                    return "walk_" + (Math.floor(t / 3) % 6)
                }
                if (stateMode === "jump") {
                    var p = jumpStep / Math.max(1, jumpTotalSteps)
                    if (p < 0.33) return "jump_0"
                    if (p < 0.67) return "jump_1"
                    return "jump_2"
                }
                if (stateMode === "sleep") {
                    return "sleep_" + (Math.floor(t / 9) % 4)
                }
                if (stateMode === "popcorn") {
                    return "popcorn_" + (Math.floor(t / 6) % 6)
                }
                if (stateMode === "dance" || stateMode === "guitar0" || stateMode === "guitar1"
                    || stateMode === "guitar2" || stateMode === "dj" || stateMode === "synth"
                    || stateMode === "drum") {
                    return stateMode + "_" + (Math.floor(t / 4) % 4)
                }
                if (stateMode === "fight") {
                    return "fight_" + (Math.floor(t / 2) % 6)
                }
                if (stateMode === "injured") {
                    return "injured_" + (Math.floor(t / 2) % 8)
                }
                if (stateMode === "bed") {
                    return "bed_" + (Math.floor(t / 7) % 4)
                }
                // sit
                if (heartTicks > 0) return "sit_happy"
                if ((t % 68) < 4) return "sit_blink"
                return "sit_" + (Math.floor(t / 9) % 4)
            }

            readonly property bool isMusicMode: {
                return stateMode === "dance" || stateMode === "guitar0" || stateMode === "guitar1"
                    || stateMode === "guitar2" || stateMode === "dj" || stateMode === "synth"
                    || stateMode === "drum"
            }

            readonly property bool shouldFlip: {
                if (stateMode === "keyboard" || stateMode === "popcorn" || stateMode === "bed"
                    || stateMode === "sleep" || isMusicMode) {
                    return false
                }
                return dir < 0
            }

            Image {
                id: catSprite
                anchors.fill: parent
                source: catItem.frameUrl(catItem.activeFrame)
                smooth: true
                mipmap: true
                fillMode: Image.PreserveAspectFit
                transform: Scale {
                    origin.x: catSprite.width / 2
                    xScale: catItem.shouldFlip ? -1 : 1
                }
            }

            // Floating heart for happy sit
            Image {
                visible: catItem.heartTicks > 0
                source: Qt.resolvedUrl("../images/heart.png")
                width: 28
                height: 28
                smooth: true
                x: (parent.width - width) / 2 + 8
                y: -6 - (26 - catItem.heartTicks) * 0.9
            }

            // Floating Zzz for sleep
            Image {
                visible: catItem.stateMode === "sleep"
                source: Qt.resolvedUrl("../images/zzz.png")
                width: 40
                height: 34
                smooth: true
                x: parent.width - width - 2
                y: -4 - Math.abs(Math.sin(catItem.tick * 0.14)) * 10
            }

            // Floating music notes for all music modes
            Image {
                visible: catItem.isMusicMode
                source: Qt.resolvedUrl("../images/note.png")
                width: 42
                height: 35
                smooth: true
                x: (parent.width - width) / 2 + Math.sin(catItem.tick * 0.12) * 14
                y: -10 - Math.abs(Math.sin(catItem.tick * 0.18)) * 10
            }

            // Comic badge for Fight / Hurt / Care / Status words
            Rectangle {
                visible: catItem.bubbleTicks > 0 && catItem.bubbleText.length > 0
                color: catItem.bubbleBg
                border.color: catItem.bubbleBorder
                border.width: 2
                radius: 5
                width: bubbleLabel.implicitWidth + 14
                height: bubbleLabel.implicitHeight + 6
                x: (parent.width - width) / 2
                y: -height + 8

                Text {
                    id: bubbleLabel
                    anchors.centerIn: parent
                    text: catItem.bubbleText
                    color: "#fffcf0"
                    font.pixelSize: 12
                    font.bold: true
                    font.family: "monospace"
                }
            }
        }
    }

    function pickNextState(cat) {
        var roll = Math.random()
        if (roll < 0.24) {
            cat.stateMode = "walk"
            cat.dir = Math.random() < 0.5 ? -1 : 1
            cat.stateTicks = 80 + Math.floor(Math.random() * 90)
        } else if (roll < 0.36) {
            cat.stateMode = "keyboard"
            cat.stateTicks = 90 + Math.floor(Math.random() * 80)
        } else if (roll < 0.48) {
            var hopDx = (Math.random() < 0.5 ? -1 : 1) * (90 + Math.floor(Math.random() * 120))
            var maxX = Math.max(0, root.width - cat.width)
            cat.jumpStartX = cat.x
            cat.jumpTargetX = Math.max(0, Math.min(maxX, cat.x + hopDx))
            cat.dir = cat.jumpTargetX >= cat.jumpStartX ? 1 : -1
            cat.jumpStep = 0
            cat.stateMode = "jump"
        } else if (roll < 0.58) {
            cat.stateMode = "popcorn"
            cat.stateTicks = 95 + Math.floor(Math.random() * 70)
        } else if (roll < 0.78) {
            // Cycle cleanly through all music modes (dance, 3 guitars, dj, synth, drum)
            cat.musicIdx = (cat.musicIdx + 1 + Math.floor(Math.random() * (root.musicPoses.length - 1))) % root.musicPoses.length
            cat.stateMode = root.musicPoses[cat.musicIdx]
            cat.stateTicks = 85 + Math.floor(Math.random() * 75)
        } else if (roll < 0.89) {
            cat.stateMode = "sleep"
            cat.stateTicks = 90 + Math.floor(Math.random() * 80)
        } else {
            cat.stateMode = "sit"
            if (Math.random() < 0.55) {
                cat.heartTicks = 26
            }
            cat.stateTicks = 60 + Math.floor(Math.random() * 55)
        }
    }

    Timer {
        interval: 40
        running: true
        repeat: true
        onTriggered: {
            root.simTick += 1
            var n = catRepeater.count
            if (n === 0) return

            // 1. Update every cat individually
            for (var i = 0; i < n; i++) {
                var cat = catRepeater.itemAt(i)
                if (!cat) continue

                cat.tick += 1
                if (cat.heartTicks > 0) cat.heartTicks -= 1
                if (cat.bubbleTicks > 0) cat.bubbleTicks -= 1
                if (cat.fightCooldown > 0) cat.fightCooldown -= 1

                // Fighting dust-cloud jitter
                if (cat.stateMode === "fight") {
                    cat.stateTicks -= 1
                    var jx = (Math.random() - 0.5) * 6
                    var jy = (Math.random() - 0.5) * 4
                    var maxFx = Math.max(0, root.width - cat.width)
                    cat.x = Math.max(0, Math.min(maxFx, cat.fightCenterX + jx))
                    cat.y = Math.max(24, Math.min(cat.floorY, cat.fightCenterY + jy))
                    if (cat.tick % 14 === 0) {
                        var fw = root.fightWords[Math.floor(Math.random() * root.fightWords.length)]
                        cat.showBubble(fw, 14, "#e6d22e2e", "#ffd646")
                    }
                    if (cat.stateTicks <= 0) {
                        var oppIdx = cat.fightOpponent
                        var wasLoser = cat.fightLoser
                        cat.fightOpponent = -1
                        cat.fightLoser = false
                        cat.fightCooldown = 280 + Math.floor(Math.random() * 140)

                        if (wasLoser) {
                            cat.fightCount += 1
                            if (cat.fightCount >= 2) {
                                // Stay in bed RIGHT where the cat last fought
                                cat.fightCount = 0
                                cat.stateMode = "bed"
                                cat.stateTicks = 240
                                cat.x = Math.max(0, Math.min(maxFx, cat.fightCenterX))
                                cat.y = Math.max(24, Math.min(cat.floorY, cat.fightCenterY))
                                cat.showBubble(Math.random() < 0.5 ? "REST..." : "SICK...", 60, "#eb263856", "#88b8ff")
                                if (oppIdx >= 0 && oppIdx < n && oppIdx !== i) {
                                    var ct = catRepeater.itemAt(oppIdx)
                                    if (ct && ct.stateMode !== "bed") {
                                        ct.caringFor = i
                                        ct.stateMode = "walk"
                                        ct.showBubble("CARE!", 45, "#eb22543d", "#7cf2b4")
                                    }
                                }
                            } else {
                                // Dizzy counter-rotating @_@ eyes + orbiting stars
                                cat.stateMode = "injured"
                                cat.stateTicks = 130
                                var hw = root.hurtWords[Math.floor(Math.random() * root.hurtWords.length)]
                                cat.showBubble(hw, 55, "#eb612028", "#ff9b9b")
                            }
                        } else if (cat.caringFor < 0) {
                            cat.stateMode = "walk"
                            cat.dir = (oppIdx >= 0 && i < oppIdx) ? -1 : 1
                            cat.stateTicks = 75
                        }
                    }
                    continue
                }

                // Bed-rest in place where the cat last fought
                if (cat.stateMode === "bed") {
                    cat.stateTicks -= 1
                    if (cat.stateTicks <= 0) {
                        cat.showBubble(Math.random() < 0.5 ? "SEHAT!" : "HEALED!", 45, "#eb22543d", "#7cf2b4")
                        cat.heartTicks = 26
                        cat.stateMode = "sit"
                        cat.stateTicks = 55
                    }
                    continue
                }

                // Injured dizzy state
                if (cat.stateMode === "injured") {
                    cat.stateTicks -= 1
                    if (cat.stateTicks <= 0) {
                        cat.stateMode = "sit"
                        cat.stateTicks = 45
                    }
                    continue
                }

                // Caretaker walking beside the bed to comfort the injured cat
                if (cat.caringFor >= 0) {
                    var patient = cat.caringFor < n ? catRepeater.itemAt(cat.caringFor) : null
                    if (!patient || patient.stateMode !== "bed") {
                        cat.caringFor = -1
                        cat.heartTicks = 24
                        cat.showBubble("YAY!", 38, "#eb22543d", "#7cf2b4")
                        cat.stateMode = "sit"
                        cat.stateTicks = 45
                    } else {
                        var sideX = (patient.x + patient.width + 12 + cat.width <= root.width)
                            ? patient.x + patient.width - 10
                            : Math.max(0, patient.x - cat.width + 10)
                        var cdx = sideX - cat.x
                        var cdy = patient.y - cat.y
                        var step = Math.max(3, root.catScale * 0.9)
                        if (Math.abs(cdx) <= step && Math.abs(cdy) <= step) {
                            cat.x = sideX
                            cat.y = patient.y
                            cat.dir = patient.x >= cat.x ? 1 : -1
                            cat.stateMode = "sit"
                            if (cat.tick % 60 === 0) {
                                var cw = root.careWords[Math.floor(Math.random() * root.careWords.length)]
                                cat.showBubble(cw, 40, "#eb22543d", "#7cf2b4")
                                cat.heartTicks = 20
                            }
                        } else {
                            cat.stateMode = "walk"
                            cat.dir = cdx >= 0 ? 1 : -1
                            cat.x += Math.max(-step, Math.min(step, cdx))
                            cat.y += Math.max(-step, Math.min(step, cdy))
                        }
                    }
                    continue
                }

                // Parabolic jump arc
                if (cat.stateMode === "jump") {
                    cat.jumpStep += 1
                    var jp = Math.min(1.0, cat.jumpStep / cat.jumpTotalSteps)
                    cat.x = cat.jumpStartX + (cat.jumpTargetX - cat.jumpStartX) * jp
                    cat.y = cat.floorY - 68 * 4 * jp * (1 - jp)
                    if (jp >= 1.0) {
                        cat.x = cat.jumpTargetX
                        cat.y = cat.floorY
                        cat.stateMode = "sit"
                        cat.stateTicks = 45 + Math.floor(Math.random() * 40)
                    }
                    continue
                }

                // Walking horizontal movement
                if (cat.stateMode === "walk") {
                    var wStep = Math.max(2.2, root.catScale * 0.72)
                    var nx = cat.x + cat.dir * wStep
                    var rightBound = Math.max(0, root.width - cat.width)
                    if (nx <= 0) {
                        nx = 0
                        cat.dir = 1
                    } else if (nx >= rightBound) {
                        nx = rightBound
                        cat.dir = -1
                    }
                    cat.x = nx
                    cat.y = cat.floorY
                } else {
                    cat.y = cat.floorY
                }

                cat.stateTicks -= 1
                if (cat.stateTicks <= 0) {
                    root.pickNextState(cat)
                }
            }

            // 2. Check multi-cat collisions for Tom & Jerry dust-cloud fights
            if (n >= 2) {
                for (var a = 0; a < n; a++) {
                    var ca = catRepeater.itemAt(a)
                    if (!ca || ca.fightCooldown > 0 || ca.caringFor >= 0) continue
                    if (ca.stateMode !== "walk" && ca.stateMode !== "sit") continue
                    for (var b = a + 1; b < n; b++) {
                        var cb = catRepeater.itemAt(b)
                        if (!cb || cb.fightCooldown > 0 || cb.caringFor >= 0) continue
                        if (cb.stateMode !== "walk" && cb.stateMode !== "sit") continue
                        if (Math.abs(ca.x - cb.x) < 78 && Math.abs(ca.y - cb.y) < 48) {
                            if (Math.random() < 0.38) {
                                var midX = (ca.x + cb.x) * 0.5
                                var midY = (ca.y + cb.y) * 0.5
                                var sep = Math.max(10, ca.width * 0.1)
                                var aLoses = Math.random() < 0.5
                                var word = root.fightWords[Math.floor(Math.random() * root.fightWords.length)]

                                ca.stateMode = "fight"
                                ca.stateTicks = 56
                                ca.fightCenterX = Math.max(0, Math.min(root.width - ca.width, midX - sep))
                                ca.fightCenterY = midY
                                ca.dir = 1
                                ca.fightOpponent = b
                                ca.fightLoser = aLoses
                                ca.showBubble(word, 16, "#e6d22e2e", "#ffd646")

                                cb.stateMode = "fight"
                                cb.stateTicks = 56
                                cb.fightCenterX = Math.max(0, Math.min(root.width - cb.width, midX + sep))
                                cb.fightCenterY = midY
                                cb.dir = -1
                                cb.fightOpponent = a
                                cb.fightLoser = !aLoses
                                cb.showBubble(word, 16, "#e6d22e2e", "#ffd646")
                            } else {
                                ca.fightCooldown = 90
                                cb.fightCooldown = 90
                            }
                            break
                        }
                    }
                }
            }
        }
    }
}
