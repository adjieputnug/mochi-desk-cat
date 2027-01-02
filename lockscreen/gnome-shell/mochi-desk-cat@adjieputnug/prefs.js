import Adw from 'gi://Adw';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

const MODELS = [
    {id: 'white_calico', label: 'White Calico Cat'},
    {id: 'orange_white', label: 'Orange White Cat'},
    {id: 'white_gray', label: 'White Gray Cat'},
    {id: 'black', label: 'Black Cat'},
    {id: 'orange', label: 'Orange Cat'},
    {id: 'black_calico', label: 'Black Calico Cat'},
    {id: 'black_white', label: 'Black White Cat'},
];
const DEFAULT_ORDER = ['white_calico', 'orange_white', 'black_calico', 'white_gray', 'black_white', 'black'];

export default class MochiDeskCatPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const settings = this.getSettings();
        const page = new Adw.PreferencesPage({title: 'Mochi Desk Cat'});
        const generalGroup = new Adw.PreferencesGroup({title: 'Lockscreen Cats'});
        const modelsGroup = new Adw.PreferencesGroup({title: 'Cat Models'});

        const parseModels = () => {
            const parts = (settings.get_string('cat-models') || '').split(',');
            const out = [];
            for (let i = 0; i < 6; i++) {
                const candidate = i < parts.length ? parts[i].trim() : '';
                const valid = MODELS.some(m => m.id === candidate);
                out.push(valid ? candidate : DEFAULT_ORDER[i % DEFAULT_ORDER.length]);
            }
            return out;
        };

        const countRow = new Adw.SpinRow({
            title: 'Number of Cats',
            adjustment: new Gtk.Adjustment({lower: 1, upper: 6, step_increment: 1, value: settings.get_int('cat-count')}),
        });
        generalGroup.add(countRow);

        const scaleRow = new Adw.SpinRow({
            title: 'Scale',
            adjustment: new Gtk.Adjustment({lower: 2, upper: 6, step_increment: 1, value: settings.get_int('cat-scale')}),
        });
        generalGroup.add(scaleRow);

        const rows = [];
        const modelNames = Gtk.StringList.new(MODELS.map(m => m.label));
        const currentModels = parseModels();

        for (let i = 0; i < 6; i++) {
            const idx = MODELS.findIndex(m => m.id === currentModels[i]);
            const row = new Adw.ComboRow({
                title: `Cat ${i + 1} Model`,
                model: modelNames,
                selected: idx >= 0 ? idx : 0,
                visible: i < settings.get_int('cat-count'),
            });
            row.connect('notify::selected', () => {
                const arr = parseModels();
                arr[i] = MODELS[row.selected].id;
                settings.set_string('cat-models', arr.join(','));
            });
            modelsGroup.add(row);
            rows.push(row);
        }

        countRow.connect('notify::value', () => {
            const val = Math.round(countRow.value);
            settings.set_int('cat-count', val);
            rows.forEach((r, idx) => {
                r.visible = idx < val;
            });
        });

        scaleRow.connect('notify::value', () => {
            settings.set_int('cat-scale', Math.round(scaleRow.value));
        });

        page.add(generalGroup);
        page.add(modelsGroup);
        window.add(page);
    }
}
