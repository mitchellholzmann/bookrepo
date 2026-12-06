import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import GoalFields from '../../../components/GoalFields';
import SelectField from '../../../components/SelectField';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: { id: number; title: string };
    goal: {
        id: number;
        title: string;
        description: string | null;
        target: number;
        minimum: number;
        currency: string;
        /** Readers gave to this goal, so its amount stays and it cannot be deleted. */
        has_money: boolean;
        chapter_id: number | null;
    };
    /** The chapters the goal can get, once readers brought it together. */
    chapters: { id: number; title: string }[] | null;
}

export default function Edit({ story, goal, chapters }: Props) {
    const goals = `/writing/stories/${story.id}/goals`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={goals} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Chapter goals of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{goal.title}</h1>
            <Form action={`${goals}/${goal.id}`} method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <GoalFields goal={goal} currency={goal.currency} errors={errors} fixedAmount={goal.has_money} />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            {chapters && (
                <section aria-labelledby="chapter-heading" className="flex max-w-xl flex-col gap-4">
                    <h2 id="chapter-heading" className="text-lg font-semibold tracking-tight">
                        The chapter of this goal
                    </h2>
                    <p className="text-sm text-zinc-600">
                        Readers brought this goal together. Until its chapter is out, the page of the story says that
                        you are working on it. The chapter thanks the readers who gave and wanted to be named.
                    </p>
                    <Form action={`${goals}/${goal.id}/chapter`} method="put" className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <SelectField
                                    label="Chapter"
                                    name="chapter"
                                    defaultValue={goal.chapter_id ?? ''}
                                    options={[
                                        ['', 'No chapter yet'],
                                        ...chapters.map((chapter): [string, string] => [
                                            String(chapter.id),
                                            chapter.title,
                                        ]),
                                    ]}
                                    error={errors.chapter}
                                />
                                <SubmitButton processing={processing}>Save chapter</SubmitButton>
                            </>
                        )}
                    </Form>
                </section>
            )}
            {goal.has_money ? (
                <p className="max-w-xl text-sm text-zinc-600">Readers gave to this goal, so it cannot be deleted.</p>
            ) : (
                <DeleteSection
                    action={`${goals}/${goal.id}`}
                    heading="Delete this goal"
                    warning="A deleted goal cannot be brought back."
                    label="Delete goal"
                />
            )}
        </AppLayout>
    );
}
