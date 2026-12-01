import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "./App";

describe("App", () => {
  it("renders Ligature heading, offline promise, and Test field", () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "Ligature" })).toBeInTheDocument();
    expect(
      screen.getByText(/Nothing you type is stored or sent anywhere/i),
    ).toBeInTheDocument();

    const input = screen.getByPlaceholderText(/Type here to preview/i);
    expect(input).toBeInTheDocument();

    fireEvent.change(input, { target: { value: "teh" } });
    expect(screen.getByRole("status")).toHaveTextContent("the");
  });
});
