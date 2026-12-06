import { EditorContent, useEditor, useEditorState, type Editor } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import { useState, type KeyboardEvent, type ReactNode } from 'react';

interface Props {
    label: string;
    name: string;
    defaultValue?: string;
    error?: string;
}

export default function RichTextEditor({ label, name, defaultValue = '', error }: Props) {
    const [html, setHtml] = useState(defaultValue);
    const labelId = `${name}-label`;
    const errorId = `${name}-error`;

    const editor = useEditor({
        extensions: [
            StarterKit.configure({
                heading: { levels: [2, 3] },
                code: false,
                codeBlock: false,
                link: { openOnClick: false, defaultProtocol: 'https', protocols: ['http', 'https', 'mailto'] },
            }),
        ],
        content: defaultValue,
        immediatelyRender: false,
        editorProps: {
            attributes: {
                class: 'rich-text min-h-96 px-4 py-3 outline-none',
                role: 'textbox',
                'aria-multiline': 'true',
                'aria-labelledby': labelId,
            },
        },
        onUpdate: ({ editor }) => setHtml(editor.isEmpty ? '' : editor.getHTML()),
    });

    return (
        <div className="flex flex-col gap-1.5">
            <span id={labelId} className="text-sm font-medium">
                {label}
            </span>
            <div
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId : undefined}
                className="rounded-md border border-zinc-300 bg-white outline-offset-2 focus-within:outline-2 focus-within:outline-zinc-900 aria-invalid:border-red-600"
            >
                {editor && <Toolbar editor={editor} />}
                <EditorContent editor={editor} />
            </div>
            <input type="hidden" name={name} value={html} />
            {error && (
                <p id={errorId} className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}

function Toolbar({ editor }: { editor: Editor }) {
    const [linking, setLinking] = useState(false);
    const active = useEditorState({
        editor,
        selector: ({ editor }) => ({
            bold: editor.isActive('bold'),
            italic: editor.isActive('italic'),
            underline: editor.isActive('underline'),
            strike: editor.isActive('strike'),
            heading: editor.isActive('heading', { level: 2 }),
            subheading: editor.isActive('heading', { level: 3 }),
            quote: editor.isActive('blockquote'),
            bulletList: editor.isActive('bulletList'),
            orderedList: editor.isActive('orderedList'),
            link: editor.isActive('link'),
        }),
    });

    return (
        <>
            <div
                role="toolbar"
                aria-label="Formatting"
                className="flex flex-wrap gap-1 border-b border-zinc-200 px-2 py-1.5"
            >
                <Tool label="Bold" pressed={active.bold} onClick={() => editor.chain().focus().toggleBold().run()}>
                    <span className="font-bold">B</span>
                </Tool>
                <Tool
                    label="Italic"
                    pressed={active.italic}
                    onClick={() => editor.chain().focus().toggleItalic().run()}
                >
                    <span className="italic">I</span>
                </Tool>
                <Tool
                    label="Underline"
                    pressed={active.underline}
                    onClick={() => editor.chain().focus().toggleUnderline().run()}
                >
                    <span className="underline">U</span>
                </Tool>
                <Tool
                    label="Strike through"
                    pressed={active.strike}
                    onClick={() => editor.chain().focus().toggleStrike().run()}
                >
                    <span className="line-through">S</span>
                </Tool>
                <Tool
                    label="Heading"
                    pressed={active.heading}
                    onClick={() => editor.chain().focus().toggleHeading({ level: 2 }).run()}
                >
                    Heading
                </Tool>
                <Tool
                    label="Small heading"
                    pressed={active.subheading}
                    onClick={() => editor.chain().focus().toggleHeading({ level: 3 }).run()}
                >
                    Small heading
                </Tool>
                <Tool
                    label="Quote"
                    pressed={active.quote}
                    onClick={() => editor.chain().focus().toggleBlockquote().run()}
                >
                    Quote
                </Tool>
                <Tool
                    label="Bullet list"
                    pressed={active.bulletList}
                    onClick={() => editor.chain().focus().toggleBulletList().run()}
                >
                    List
                </Tool>
                <Tool
                    label="Numbered list"
                    pressed={active.orderedList}
                    onClick={() => editor.chain().focus().toggleOrderedList().run()}
                >
                    Numbered list
                </Tool>
                <Tool label="Divider" onClick={() => editor.chain().focus().setHorizontalRule().run()}>
                    Divider
                </Tool>
                <Tool label="Link" pressed={active.link || linking} onClick={() => setLinking(!linking)}>
                    Link
                </Tool>
            </div>
            {linking && <LinkTool editor={editor} close={() => setLinking(false)} />}
        </>
    );
}

function Tool({
    label,
    pressed,
    onClick,
    children,
}: {
    label: string;
    pressed?: boolean;
    onClick: () => void;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            aria-label={label}
            aria-pressed={pressed}
            onClick={onClick}
            className="min-w-8 cursor-pointer rounded px-2 py-1 text-sm text-zinc-700 outline-offset-2 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-pressed:bg-zinc-200 aria-pressed:text-zinc-900"
        >
            {children}
        </button>
    );
}

function LinkTool({ editor, close }: { editor: Editor; close: () => void }) {
    const [address, setAddress] = useState<string>(editor.getAttributes('link').href ?? '');

    function apply() {
        const href = address.trim();

        if (href === '') {
            editor.chain().focus().extendMarkRange('link').unsetLink().run();
        } else {
            editor.chain().focus().extendMarkRange('link').setLink({ href }).run();
        }

        close();
    }

    // Enter would otherwise send the whole form the editor is part of.
    function applyOnEnter(event: KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'Enter') {
            event.preventDefault();
            apply();
        }
    }

    return (
        <div className="flex flex-wrap items-center gap-2 border-b border-zinc-200 px-2 py-1.5">
            <label htmlFor="link-address" className="text-sm font-medium">
                Link address
            </label>
            <input
                id="link-address"
                type="url"
                value={address}
                onChange={(event) => setAddress(event.target.value)}
                onKeyDown={applyOnEnter}
                placeholder="https://"
                autoFocus
                className="min-w-48 grow rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900"
            />
            <button
                type="button"
                onClick={apply}
                className="cursor-pointer rounded-md bg-zinc-900 px-3 py-1 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
            >
                {address.trim() === '' ? 'Remove link' : 'Set link'}
            </button>
        </div>
    );
}
