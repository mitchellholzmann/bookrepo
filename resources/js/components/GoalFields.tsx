import { toAmountInput } from '../lib/money';
import Field from './Field';
import TextAreaField from './TextAreaField';

interface Props {
    goal?: {
        title: string;
        description: string | null;
        target: number;
        minimum: number;
    };
    currency: string;
    errors: { title?: string; description?: string; target?: string; minimum?: string };
    /** Readers gave to the goal, so what it asks for can no longer change. */
    fixedAmount?: boolean;
}

export default function GoalFields({ goal, currency, errors, fixedAmount = false }: Props) {
    const money = currency.toUpperCase();

    return (
        <>
            <Field
                label="Title"
                name="title"
                defaultValue={goal?.title}
                maxLength={100}
                required
                hint="What readers get when the goal is reached, such as An extra chapter this month."
                error={errors.title}
            />
            <TextAreaField
                label="Description"
                name="description"
                defaultValue={goal?.description ?? ''}
                rows={3}
                maxLength={1000}
                error={errors.description}
            />
            <Field
                label={`Amount in ${money}`}
                name="target"
                defaultValue={toAmountInput(goal?.target ?? null)}
                inputMode="decimal"
                maxLength={10}
                required
                readOnly={fixedAmount}
                hint={
                    fixedAmount
                        ? 'Readers gave to this goal, so its amount stays as it is.'
                        : 'What readers bring together for this chapter.'
                }
                error={errors.target}
            />
            <Field
                label={`Smallest contribution in ${money}`}
                name="minimum"
                defaultValue={toAmountInput(goal?.minimum ?? null)}
                inputMode="decimal"
                maxLength={10}
                hint="Every payment costs you a fee, so very small ones bring in little. Leave this empty for 1.00."
                error={errors.minimum}
            />
        </>
    );
}
