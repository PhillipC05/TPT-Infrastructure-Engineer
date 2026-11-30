import { SavedDesigns } from '../components/design/SavedDesigns';

export default function DrawingsPage() {
  return (
    <SavedDesigns
      title="Drawings"
      description="Cross-sections and plans of the designs saved to a project. Dimensions are in metres."
      defaultTab="section"
    />
  );
}
